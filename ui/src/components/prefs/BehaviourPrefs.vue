<template>
  <div v-if="prefs" class="tab">
    <MSelect
      :model-value="prefs.on_quit"
      label="Quitting while VMs run"
      :options="quitOptions"
      :hint="quitHint"
      class="prefs__narrow"
      data-test="pref-on-quit"
      @update:model-value="setQuit"
    />
    <MNumberInput
      v-model="timeout"
      label="Shutdown timeout"
      unit="s"
      :min="timeoutMin"
      :max="timeoutMax"
      :error="timeoutError"
      :hint="`How long Shut Down waits for the guest to power off before it offers Force Stop (and, when quitting, forces it). ${timeoutMin}–${timeoutMax} s.`"
      class="prefs__narrow"
      data-test="pref-timeout"
    />
    <MNumberInput
      v-model="keepLogs"
      label="QEMU logs per VM"
      :min="logsMin"
      :max="logsMax"
      :error="logsError"
      hint="Each start writes a log in the VM's logs folder; older ones are deleted."
      class="prefs__narrow"
      data-test="pref-keep-logs"
    />
  </div>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapActions, mapState } from 'pinia'
import type { QuitAction } from '../../bindings'
import { usePrefsStore } from '../../stores/prefs'
import MNumberInput from '../ui/MNumberInput.vue'
import MSelect from '../ui/MSelect.vue'

const SAVE_DELAY_MS = 500
// Same limits as the backend (prefs.rs).
const TIMEOUT_MIN = 5
const TIMEOUT_MAX = 600
const LOGS_MIN = 1
const LOGS_MAX = 100

const QUIT_HINTS: Record<QuitAction, string> = {
  ask: 'Jellybean asks whether to keep the VMs running or shut them down.',
  shut_down: 'Every VM is shut down first, then Jellybean quits.',
  keep_running:
    'The VMs keep running in the background; Jellybean reconnects to them when it opens again.',
}

/** Quitting with VMs running, the shutdown timeout and log retention. */
export default defineComponent({
  name: 'BehaviourPrefs',
  components: { MNumberInput, MSelect },
  data() {
    return {
      quitOptions: [
        { value: 'ask', label: 'Ask each time' },
        { value: 'shut_down', label: 'Shut them down' },
        { value: 'keep_running', label: 'Keep them running' },
      ],
      timeoutMin: TIMEOUT_MIN,
      timeoutMax: TIMEOUT_MAX,
      logsMin: LOGS_MIN,
      logsMax: LOGS_MAX,
      timeout: 60,
      keepLogs: 5,
      timer: null as ReturnType<typeof setTimeout> | null,
    }
  },
  computed: {
    ...mapState(usePrefsStore, ['prefs']),
    quitHint(): string {
      return this.prefs ? QUIT_HINTS[this.prefs.on_quit] : ''
    },
    timeoutError(): string {
      return inRange(this.timeout, TIMEOUT_MIN, TIMEOUT_MAX)
        ? ''
        : `Between ${TIMEOUT_MIN} and ${TIMEOUT_MAX} seconds.`
    },
    logsError(): string {
      return inRange(this.keepLogs, LOGS_MIN, LOGS_MAX)
        ? ''
        : `Between ${LOGS_MIN} and ${LOGS_MAX}.`
    },
  },
  watch: {
    prefs: {
      immediate: true,
      handler() {
        if (!this.prefs) return
        this.timeout = this.prefs.shutdown_timeout_secs
        this.keepLogs = this.prefs.keep_logs
      },
    },
    timeout() {
      this.saveSoon()
    },
    keepLogs() {
      this.saveSoon()
    },
  },
  beforeUnmount() {
    this.flush()
  },
  methods: {
    ...mapActions(usePrefsStore, { savePrefs: 'update' }),
    setQuit(value: string | number) {
      void this.savePrefs({ on_quit: value as QuitAction })
    },
    /** Numbers save once typing pauses, and only when valid. */
    saveSoon() {
      if (this.timer) clearTimeout(this.timer)
      this.timer = setTimeout(() => this.flush(), SAVE_DELAY_MS)
    },
    flush() {
      if (!this.timer) return
      clearTimeout(this.timer)
      this.timer = null
      if (this.timeoutError || this.logsError || !this.prefs) return
      if (
        this.prefs.shutdown_timeout_secs === this.timeout &&
        this.prefs.keep_logs === this.keepLogs
      )
        return
      void this.savePrefs({ shutdown_timeout_secs: this.timeout, keep_logs: this.keepLogs })
    },
  },
})

function inRange(n: number, min: number, max: number): boolean {
  return Number.isInteger(n) && n >= min && n <= max
}
</script>

<style src="../settings/tabs/tab.css" scoped></style>
<style src="./prefs.css" scoped></style>
