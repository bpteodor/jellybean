import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'

const rfbs = vi.hoisted(() => [] as FakeRfb[])
interface FakeRfb extends EventTarget {
  url: string
  options: { credentials?: { password?: string } }
  scaleViewport: boolean
  resizeSession: boolean
  background: string
  disconnected: boolean
  disconnect(): void
  sendCredentials: ReturnType<typeof vi.fn>
  /** What reached the wire: noVNC's own sendKey, under the console's routing. */
  sent: ReturnType<typeof vi.fn>
  sendKey(keysym: number, code: string | null, down?: boolean): void
  focus: ReturnType<typeof vi.fn>
  clipboardPasteFrom: ReturnType<typeof vi.fn>
  fire(name: string, detail?: unknown): void
}
vi.mock('@novnc/novnc', () => ({
  default: class extends EventTarget {
    url: string
    options: unknown
    scaleViewport = false
    resizeSession = false
    clipViewport = false
    background = ''
    disconnected = false
    sendCredentials = vi.fn()
    sent = vi.fn()
    sendKey(keysym: number, code: string | null, down?: boolean) {
      this.sent(keysym, code, down)
    }
    focus = vi.fn()
    clipboardPasteFrom = vi.fn()
    constructor(target: HTMLElement, url: string, options: unknown) {
      super()
      target.appendChild(document.createElement('canvas'))
      this.url = url
      this.options = options
      rfbs.push(this as unknown as FakeRfb)
    }
    disconnect() {
      this.disconnected = true
    }
    fire(name: string, detail?: unknown) {
      this.dispatchEvent(new CustomEvent(name, { detail }))
    }
  },
}))

const clip = vi.hoisted(() => ({ readText: vi.fn(), writeText: vi.fn() }))
vi.mock('@tauri-apps/plugin-clipboard-manager', () => clip)

// The guest layout's keymap: H is Shift+H, i is I, Enter; z sits on the Y key (German).
const keymap = vi.hoisted(() => vi.fn())
vi.mock('../bindings', () => ({ commands: { keyboardMap: keymap } }))
const KEYMAP = [
  { keysym: 0x48, char: 0x48, code: 'KeyH', shift: true, altgr: false },
  { keysym: 0x69, char: 0x69, code: 'KeyI', shift: false, altgr: false },
  { keysym: 0x7a, char: 0x7a, code: 'KeyY', shift: false, altgr: false },
  { keysym: 0xff0d, char: 0x0d, code: 'Enter', shift: false, altgr: false },
]

import VncConsole, { reconnectDelay } from '../components/console/VncConsole.vue'

const last = () => rfbs[rfbs.length - 1]

function mountVnc(password = 'pw123456') {
  return mount(VncConsole, { props: { url: 'ws://127.0.0.1:5701', password } })
}

describe('VncConsole', () => {
  beforeEach(() => {
    clip.readText.mockReset().mockResolvedValue('')
    clip.writeText.mockReset().mockResolvedValue(undefined)
    keymap.mockReset().mockResolvedValue(KEYMAP)
    rfbs.length = 0
    vi.useFakeTimers()
  })
  afterEach(() => vi.useRealTimers())

  it('connects on mount with the password and scales to the window', () => {
    const w = mountVnc()
    expect(rfbs).toHaveLength(1)
    expect(last().url).toBe('ws://127.0.0.1:5701')
    expect(last().options.credentials?.password).toBe('pw123456')
    expect(last().scaleViewport).toBe(true)
    expect(w.find('[data-test="vnc-overlay"]').text()).toBe('Connecting…')
  })

  it('hides the overlay once connected and sends credentials when asked', async () => {
    const w = mountVnc()
    last().fire('credentialsrequired')
    expect(last().sendCredentials).toHaveBeenCalledWith({ password: 'pw123456' })
    last().fire('connect')
    await flushPromises()
    expect(w.find('[data-test="vnc-overlay"]').exists()).toBe(false)
    expect(last().focus).toHaveBeenCalled()
    expect(w.emitted('status')).toEqual([['connected']])
  })

  it('reconnects after a drop, backing off', async () => {
    const w = mountVnc()
    last().fire('connect')
    last().fire('disconnect', { clean: false })
    await flushPromises()
    expect(rfbs[0].disconnected).toBe(true)
    expect(w.find('[data-test="vnc-overlay"]').text()).toBe('Reconnecting…')
    vi.advanceTimersByTime(reconnectDelay(0))
    expect(rfbs).toHaveLength(2)
    last().fire('disconnect', { clean: false })
    vi.advanceTimersByTime(reconnectDelay(0))
    expect(rfbs).toHaveLength(2)
    vi.advanceTimersByTime(reconnectDelay(1))
    expect(rfbs).toHaveLength(3)
    expect([0, 1, 2, 3, 10].map(reconnectDelay)).toEqual([500, 1000, 2000, 4000, 5000])
  })

  it('stops on a refused password and reports it', async () => {
    const w = mountVnc()
    last().fire('securityfailure', { status: 1 })
    last().fire('disconnect', { clean: false })
    await flushPromises()
    vi.advanceTimersByTime(10_000)
    expect(rfbs).toHaveLength(1)
    expect(w.emitted('authFailed')).toHaveLength(1)
    expect(w.find('[data-test="vnc-overlay"]').text()).toContain('refused')
  })

  it('reconnects at once when the password changes', async () => {
    const w = mountVnc()
    await w.setProps({ password: 'newpass1' })
    expect(rfbs).toHaveLength(2)
    expect(rfbs[0].disconnected).toBe(true)
    expect(last().options.credentials?.password).toBe('newpass1')
  })

  it('fits (asking the guest to resize) or shows 1:1', async () => {
    const w = mountVnc()
    expect(last().scaleViewport).toBe(true)
    expect(last().resizeSession).toBe(true)
    await w.setProps({ scale: 'actual' })
    expect(last().scaleViewport).toBe(false)
    expect(last().resizeSession).toBe(false)
    expect(rfbs).toHaveLength(1)
  })

  it('sends key combinations through noVNC', () => {
    const w = mountVnc()
    w.vm.sendKeys([
      { keysym: 0xffe9, code: 'AltLeft' },
      { keysym: 0xff09, code: 'Tab' },
    ])
    expect(last().sent.mock.calls).toEqual([
      [0xffe9, 'AltLeft', true],
      [0xff09, 'Tab', true],
      [0xff09, 'Tab', false],
      [0xffe9, 'AltLeft', false],
    ])
  })

  it('sends typed keys as scancodes, or as characters when set', async () => {
    const w = mountVnc()
    last().sendKey(0x79, 'KeyY', true) // what noVNC's keyboard handler calls
    expect(last().sent).toHaveBeenLastCalledWith(0x79, 'KeyY', true)
    await w.setProps({ keyboardInput: 'characters', keyboardLayout: 'de' })
    await flushPromises()
    expect(keymap).toHaveBeenLastCalledWith('de')
    last().sendKey(0x7a, 'KeyZ', true) // z goes as the guest's key for z
    expect(last().sent).toHaveBeenLastCalledWith(0x7a, 'KeyY', false)
    last().sendKey(0xffe9, 'MetaLeft', true) // noVNC's ⌘ as Alt: stays Super
    expect(last().sent).toHaveBeenLastCalledWith(0xffeb, 'MetaLeft', true)
    // Key combos from the toolbar stay physical.
    w.vm.sendKeys([{ keysym: 0xff09, code: 'Tab' }])
    expect(last().sent).toHaveBeenLastCalledWith(0xff09, 'Tab', false)
  })

  it('types the clipboard with the keys of the guest layout', async () => {
    vi.useRealTimers()
    clip.readText.mockResolvedValue('Hi\n')
    const w = mountVnc()
    last().fire('connect')
    await flushPromises()
    last().sent.mockClear()
    await w.vm.typeClipboard()
    expect(last().sent.mock.calls).toEqual([
      [0xffe1, 'ShiftLeft', true],
      [0x48, 'KeyH', true],
      [0x48, 'KeyH', false],
      [0xffe1, 'ShiftLeft', false],
      [0x69, 'KeyI', true],
      [0x69, 'KeyI', false],
      [0xff0d, 'Enter', true],
      [0xff0d, 'Enter', false],
    ])
  })

  it('types keysyms when the keymap cannot be read', async () => {
    vi.useRealTimers()
    keymap.mockRejectedValue(new Error('no QEMU'))
    clip.readText.mockResolvedValue('i')
    const w = mountVnc()
    last().fire('connect')
    await flushPromises()
    last().sent.mockClear()
    await w.vm.typeClipboard()
    expect(last().sent.mock.calls).toEqual([
      [0x69, null, true],
      [0x69, null, false],
    ])
  })

  it('reports the guest resolution when the canvas changes size', async () => {
    vi.useRealTimers()
    const w = mountVnc()
    const canvas = w.find('canvas').element as HTMLCanvasElement
    canvas.width = 1280
    canvas.height = 720
    await new Promise((r) => setTimeout(r, 0))
    expect(w.emitted('resolution')?.at(-1)).toEqual([{ width: 1280, height: 720 }])
  })

  it('shares text between the guest and the Mac clipboard', async () => {
    clip.readText.mockResolvedValue('from the mac')
    const w = mountVnc()
    // Connected: the Mac clipboard goes to the guest.
    last().fire('connect')
    await flushPromises()
    expect(last().clipboardPasteFrom).toHaveBeenCalledWith('from the mac')
    // Unchanged on focus: not sent again.
    window.dispatchEvent(new Event('focus'))
    await flushPromises()
    expect(last().clipboardPasteFrom).toHaveBeenCalledTimes(1)
    // Copied in the guest: onto the Mac clipboard.
    last().fire('clipboard', { text: 'from the guest' })
    await flushPromises()
    expect(clip.writeText).toHaveBeenCalledWith('from the guest')
    // That text coming back on focus is not echoed to the guest.
    clip.readText.mockResolvedValue('from the guest')
    window.dispatchEvent(new Event('focus'))
    await flushPromises()
    expect(last().clipboardPasteFrom).toHaveBeenCalledTimes(1)
    // New Mac text on focus is.
    clip.readText.mockResolvedValue('newer')
    window.dispatchEvent(new Event('focus'))
    await flushPromises()
    expect(last().clipboardPasteFrom).toHaveBeenLastCalledWith('newer')
    w.unmount()
  })

  it('disconnects for good when unmounted', () => {
    const w = mountVnc()
    w.unmount()
    expect(rfbs[0].disconnected).toBe(true)
    vi.advanceTimersByTime(10_000)
    expect(rfbs).toHaveLength(1)
  })
})
