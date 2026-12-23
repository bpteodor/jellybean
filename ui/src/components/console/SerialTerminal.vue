<template>
  <div class="serial-term" data-test="serial-terminal">
    <div ref="host" class="serial-term__host" />
    <p v-if="error" class="serial-term__error" role="status" data-test="terminal-error">
      {{ error }}
    </p>
  </div>
</template>

<script lang="ts">
import { defineComponent, markRaw } from 'vue'
import { Terminal } from '@xterm/xterm'
import { FitAddon } from '@xterm/addon-fit'
import '@xterm/xterm/css/xterm.css'
import { call, toApiError } from '../../api'
import { commands, events } from '../../bindings'

/**
 * The VM's first serial port as an interactive terminal (xterm.js), bridged to
 * `run/serial.sock` by the backend. Attaches when mounted, detaches when unmounted.
 */
export default defineComponent({
  name: 'SerialTerminal',
  props: {
    vmId: { type: String, required: true },
  },
  data() {
    return {
      term: null as Terminal | null,
      fit: null as FitAddon | null,
      resize: null as ResizeObserver | null,
      unlisten: null as null | (() => void),
      error: '',
      gone: false,
    }
  },
  async mounted() {
    const term = markRaw(
      new Terminal({
        cursorBlink: true,
        convertEol: false,
        fontFamily: "'JetBrains Mono', ui-monospace, Menlo, monospace",
        fontSize: 13,
        theme: { background: '#000000' },
      }),
    )
    const fit = markRaw(new FitAddon())
    term.loadAddon(fit)
    term.open(this.$refs.host as HTMLElement)
    this.term = term
    this.fit = fit
    this.refit()
    if (typeof ResizeObserver !== 'undefined') {
      this.resize = new ResizeObserver(() => this.refit())
      this.resize.observe(this.$refs.host as HTMLElement)
    }
    term.onData((data) => void this.send(data))
    try {
      const unlisten = await events.vmTerminal.listen((e) => {
        if (e.payload.id !== this.vmId) return
        if (e.payload.data) this.term?.write(e.payload.data)
        if (e.payload.closed) this.error = 'The serial port closed (the VM stopped).'
      })
      if (this.gone) unlisten()
      else this.unlisten = unlisten
    } catch {
      // Not in Tauri.
    }
    if (this.gone) return
    try {
      await call(commands.terminalAttach, this.vmId)
      this.error = ''
      term.focus()
    } catch (error) {
      this.error = toApiError(error).message
    }
  },
  beforeUnmount() {
    this.gone = true
    this.resize?.disconnect()
    this.unlisten?.()
    void call(commands.terminalDetach, this.vmId).catch(() => {})
    this.term?.dispose()
  },
  methods: {
    refit() {
      try {
        this.fit?.fit()
      } catch {
        // Not laid out yet (hidden tab).
      }
    },
    async send(data: string) {
      try {
        await call(commands.terminalSend, this.vmId, data)
      } catch (error) {
        this.error = toApiError(error).message
      }
    },
    /** Gives the terminal the keyboard focus (when its tab is shown). */
    focus() {
      this.refit()
      this.term?.focus()
    },
  },
})
</script>

<style scoped>
.serial-term {
  position: relative;
  display: flex;
  flex: 1;
  min-width: 0;
  min-height: 0;
  padding: var(--space-2);
  background: #000;
}
.serial-term__host {
  flex: 1;
  min-width: 0;
  min-height: 0;
}
.serial-term__error {
  position: absolute;
  right: var(--space-3);
  bottom: var(--space-3);
  margin: 0;
  padding: 4px 10px;
  border-radius: var(--radius-md);
  background: rgb(255 255 255 / 12%);
  color: #e4e4e8;
  font-size: var(--text-sm);
}
</style>
