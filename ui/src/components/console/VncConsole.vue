<template>
  <div class="vnc" data-test="vnc">
    <div ref="screen" class="vnc__screen" />
    <div v-if="status !== 'connected'" class="vnc__overlay" role="status" data-test="vnc-overlay">
      <span v-if="status !== 'failed'" class="vnc__spinner" aria-hidden="true" />
      <p>{{ statusText }}</p>
    </div>
  </div>
</template>

<script lang="ts">
import { defineComponent, markRaw, type PropType } from 'vue'
import RFB from '@novnc/novnc'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { readText, writeText } from '@tauri-apps/plugin-clipboard-manager'
import type { KeyboardInput } from '../../bindings'
import type { ScaleMode } from '../../stores/console'
import { useToastsStore } from '../../stores/toasts'
import { call } from '../../api'
import { commands } from '../../bindings'
import { CharacterInput, GuestLayout, typeText, MAX_TYPED } from './keyboard'
import { PointerCapture } from './pointerCapture'
import { pressCombo, type Key } from './sendKeys'

/** Holds and hides the host cursor through the window (when Pointer Lock is missing). */
async function grabCursor(on: boolean) {
  const win = getCurrentWindow()
  await win.setCursorGrab(on)
  await win.setCursorVisible(!on)
}

export type VncStatus = 'connecting' | 'connected' | 'reconnecting' | 'failed'

/** How long to wait before reconnecting after a dropped connection, by attempt. */
export function reconnectDelay(attempt: number): number {
  return Math.min(500 * 2 ** attempt, 5000)
}

/**
 * A VM's screen: wraps noVNC's RFB client. Connects when mounted, disconnects when
 * unmounted, and reconnects when the connection drops (the VM rebooting its display,
 * a hiccup) with a "Connecting…" overlay meanwhile.
 */
export default defineComponent({
  name: 'VncConsole',
  props: {
    /** The `ws://` URL of QEMU's VNC WebSocket. */
    url: { type: String, required: true },
    password: { type: String, required: true },
    /** Fit to the window, or 1:1 with scrollbars when larger. */
    scale: { type: String as PropType<ScaleMode>, default: 'fit' },
    /** Keys go as scancodes (physical) or as characters for QEMU's keymap. */
    keyboardInput: { type: String as PropType<KeyboardInput>, default: 'physical' },
    /** The guest's keyboard layout (a QEMU keymap name), for characters and Type Clipboard. */
    keyboardLayout: { type: String, default: 'en-us' },
  },
  emits: {
    /** The connection state changed. */
    status: (status: VncStatus) => typeof status === 'string',
    /** The server refused the password (it changes on every boot): fetch it again. */
    authFailed: () => true,
    /** Mouse capture started or ended. */
    captured: (on: boolean) => typeof on === 'boolean',
    /** The guest's screen size changed. */
    resolution: (size: { width: number; height: number }) => size.width > 0,
  },
  data() {
    return {
      rfb: null as RFB | null,
      status: 'connecting' as VncStatus,
      attempt: 0,
      timer: undefined as ReturnType<typeof setTimeout> | undefined,
      closing: false,
      capture: null as PointerCapture | null,
      resolutionObserver: null as MutationObserver | null,
      /** The text last passed between the clipboards, either way. */
      lastClipboard: null as string | null,
      /** noVNC's own `sendKey`: the toolbar's key combos always go as physical keys. */
      rawSendKey: null as RFB['sendKey'] | null,
      typing: false,
      /** The guest's layout, once its keymap is read (null: not read, or unreadable). */
      layout: null as GuestLayout | null,
      chars: null as CharacterInput | null,
    }
  },
  computed: {
    statusText(): string {
      switch (this.status) {
        case 'reconnecting':
          return 'Reconnecting…'
        case 'failed':
          return 'The screen refused the connection.'
        default:
          return 'Connecting…'
      }
    },
  },
  watch: {
    url() {
      this.reconnectNow()
    },
    password() {
      this.reconnectNow()
    },
    keyboardLayout() {
      void this.loadLayout()
    },
    scale() {
      if (this.rfb) this.applyScale(this.rfb)
    },
  },
  mounted() {
    this.capture = markRaw(
      new PointerCapture(
        this.$el as HTMLElement,
        () => (this.$refs.screen as HTMLElement | undefined)?.querySelector('canvas') ?? null,
        (on) => this.$emit('captured', on),
        grabCursor,
      ),
    )
    this.watchResolution()
    window.addEventListener('focus', this.sendHostClipboard)
    void this.loadLayout()
    this.connect()
  },
  beforeUnmount() {
    window.removeEventListener('focus', this.sendHostClipboard)
    this.resolutionObserver?.disconnect()
    void this.capture?.stop()
    this.closing = true
    clearTimeout(this.timer)
    this.drop()
  },
  methods: {
    connect() {
      const target = this.$refs.screen as HTMLElement
      const rfb = markRaw(new RFB(target, this.url, { credentials: { password: this.password } }))
      this.applyScale(rfb)
      rfb.background = '#000'
      // noVNC's keyboard handler calls `this.sendKey`: route its keys through the mode.
      const raw = rfb.sendKey.bind(rfb)
      const send = (keysym: number, code: string | null, down: boolean) => raw(keysym, code, down)
      const chars = markRaw(new CharacterInput(send))
      chars.layout = this.layout
      const route = (keysym: number, code: string | null, down: boolean) => {
        if (this.keyboardInput === 'characters') chars.key(keysym, code, down)
        else raw(keysym, code, down)
      }
      rfb.sendKey = (keysym, code, down) => {
        if (down !== undefined) return route(keysym, code, down)
        route(keysym, code, true)
        route(keysym, code, false)
      }
      this.rawSendKey = raw
      this.chars = chars
      rfb.addEventListener('connect', this.onConnect)
      rfb.addEventListener('disconnect', this.onDisconnect)
      rfb.addEventListener('credentialsrequired', this.onCredentials)
      rfb.addEventListener('securityfailure', this.onSecurityFailure)
      rfb.addEventListener('clipboard', this.onGuestClipboard)
      this.rfb = rfb
    },
    /** Fit: ask the guest to take the window's size (VirtIO GPU does, see
     * docs/research/resize.md) and scale whatever difference remains. 1:1: neither. */
    applyScale(rfb: RFB) {
      rfb.clipViewport = false
      rfb.scaleViewport = this.scale === 'fit'
      rfb.resizeSession = this.scale === 'fit'
    },
    /** Reports the guest's screen size whenever noVNC resizes its canvas. */
    watchResolution() {
      const screen = this.$refs.screen as HTMLElement
      const report = () => {
        const canvas = screen.querySelector('canvas')
        if (canvas && canvas.width > 0 && canvas.height > 0)
          this.$emit('resolution', { width: canvas.width, height: canvas.height })
      }
      this.resolutionObserver = new MutationObserver(report)
      this.resolutionObserver.observe(screen, {
        subtree: true,
        childList: true,
        attributes: true,
        attributeFilter: ['width', 'height'],
      })
    },
    /** Disconnects without reconnecting. */
    drop() {
      const rfb = this.rfb
      if (!rfb) return
      this.rfb = null
      this.rawSendKey = null
      this.chars = null
      rfb.removeEventListener('connect', this.onConnect)
      rfb.removeEventListener('disconnect', this.onDisconnect)
      rfb.removeEventListener('credentialsrequired', this.onCredentials)
      rfb.removeEventListener('securityfailure', this.onSecurityFailure)
      rfb.removeEventListener('clipboard', this.onGuestClipboard)
      try {
        rfb.disconnect()
      } catch {
        // Already closed.
      }
    },
    reconnectNow() {
      clearTimeout(this.timer)
      this.drop()
      this.attempt = 0
      this.setStatus('connecting')
      this.connect()
    },
    setStatus(status: VncStatus) {
      if (this.status === status) return
      this.status = status
      this.$emit('status', status)
    },
    onConnect() {
      this.attempt = 0
      this.setStatus('connected')
      this.rfb?.focus({ preventScroll: true })
      void this.sendHostClipboard()
    },
    /** Text copied in the guest (needs spice-vdagent there) goes to the Mac clipboard. */
    async onGuestClipboard(event: Event) {
      const text = (event as CustomEvent<{ text: string }>).detail?.text
      if (typeof text !== 'string' || text === this.lastClipboard) return
      this.lastClipboard = text
      try {
        await writeText(text)
      } catch {
        // No clipboard access (tests, browser preview).
      }
    },
    /** The Mac clipboard goes to the guest when the console gets focus. */
    async sendHostClipboard() {
      if (this.status !== 'connected' || !this.rfb) return
      let text: string | null = null
      try {
        text = await readText()
      } catch {
        text = null // empty or not text
      }
      if (!text || text === this.lastClipboard) return
      this.lastClipboard = text
      this.rfb?.clipboardPasteFrom(text)
    },
    onDisconnect() {
      void this.capture?.stop()
      this.drop()
      if (this.closing || this.status === 'failed') return
      this.setStatus('reconnecting')
      this.timer = setTimeout(() => {
        if (!this.closing) this.connect()
      }, reconnectDelay(this.attempt++))
    },
    onCredentials() {
      this.rfb?.sendCredentials({ password: this.password })
    },
    onSecurityFailure() {
      this.setStatus('failed')
      this.$emit('authFailed')
    },
    /** Captures the mouse (release with ⌃⌥, or Esc). */
    async captureMouse() {
      if (this.status !== 'connected') return
      await this.capture?.start()
      this.focus()
    },
    async releaseMouse() {
      await this.capture?.stop()
    },
    /** Presses a key combination in the guest. */
    sendKeys(keys: Key[]) {
      const send = this.rawSendKey
      if (!send) return
      pressCombo(keys, (keysym, code, down) => send(keysym, code, down))
      this.focus()
    },
    /** Reads the keymap of the guest's layout. Without it, keys go as keysyms only. */
    async loadLayout() {
      const name = this.keyboardLayout
      let layout: GuestLayout | null = null
      try {
        layout = markRaw(new GuestLayout(await call(commands.keyboardMap, name)))
      } catch {
        layout = null
      }
      if (name !== this.keyboardLayout) return
      this.layout = layout
      if (this.chars) this.chars.layout = layout
    },
    /**
     * Types the Mac clipboard's text as key presses: each character goes as the key that types
     * it on the VM's keyboard layout, with Shift or AltGr as needed. For guests without a
     * clipboard agent (installers, text consoles).
     */
    async typeClipboard() {
      const send = this.rawSendKey
      if (!send || this.typing || this.status !== 'connected') return
      let text = ''
      try {
        text = (await readText()) ?? ''
      } catch {
        text = ''
      }
      if (!text) {
        useToastsStore().push({ kind: 'info', title: 'The clipboard has no text to type.' })
        return
      }
      if (text.length > MAX_TYPED)
        useToastsStore().push({
          kind: 'warning',
          title: `Typing the first ${MAX_TYPED.toLocaleString()} characters only.`,
        })
      this.focus()
      this.typing = true
      try {
        const done = await typeText(
          text,
          (keysym, code, down) => {
            if (this.rawSendKey !== send) return false
            send(keysym, code, down)
            return true
          },
          this.layout,
        )
        if (done.missing > 0)
          useToastsStore().push({
            kind: 'warning',
            title: `${done.missing.toLocaleString()} characters aren’t on the guest’s keyboard layout and were left out.`,
          })
      } finally {
        this.typing = false
      }
    },
    /** Sends Ctrl+Alt+Del to the guest. */
    sendCtrlAltDel() {
      this.rfb?.sendCtrlAltDel()
      this.focus()
    },
    /** Gives the screen the keyboard focus. */
    focus() {
      this.rfb?.focus({ preventScroll: true })
    },
  },
})
</script>

<style scoped>
.vnc {
  position: relative;
  flex: 1;
  min-width: 0;
  min-height: 0;
  background: #000;
}
.vnc--captured,
.vnc--captured :deep(canvas) {
  cursor: none !important;
}
.vnc__screen {
  position: absolute;
  inset: 0;
}
.vnc__overlay {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: var(--space-3);
  background: rgb(0 0 0 / 70%);
  color: #e4e4e8;
}
.vnc__overlay p {
  margin: 0;
}
.vnc__spinner {
  width: 22px;
  height: 22px;
  border: 2px solid rgb(255 255 255 / 25%);
  border-top-color: #fff;
  border-radius: 50%;
  animation: vnc-spin 0.8s linear infinite;
}
@keyframes vnc-spin {
  to {
    transform: rotate(360deg);
  }
}
</style>
