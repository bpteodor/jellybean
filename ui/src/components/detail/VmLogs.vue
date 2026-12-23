<template>
  <MCard title="Logs" class="vm-logs" data-test="vm-logs">
    <template #actions>
      <MButton size="sm" :loading="copying" data-test="copy-diagnostics" @click="copyDiagnostics">
        <template #icon><ClipboardCopy /></template>
        Copy Diagnostics
      </MButton>
    </template>

    <div v-if="logs.length" class="vm-logs__bar">
      <MSelect
        v-model="selected"
        :options="logOptions"
        aria-label="Log"
        class="vm-logs__select"
        data-test="log-select"
      />
      <MToggle v-model="problemsOnly" label="Warnings and errors only" data-test="log-problems" />
      <span class="vm-logs__spacer" />
      <span v-if="counts.error || counts.warning" class="vm-logs__counts" data-test="log-counts">
        <span v-if="counts.error" class="vm-logs__count vm-logs__count--error">
          {{ counts.error }} {{ counts.error === 1 ? 'error' : 'errors' }}
        </span>
        <span v-if="counts.warning" class="vm-logs__count vm-logs__count--warning">
          {{ counts.warning }} {{ counts.warning === 1 ? 'warning' : 'warnings' }}
        </span>
      </span>
      <MIconButton label="Reload" data-test="log-reload" @click="reload"><RefreshCw /></MIconButton>
      <MIconButton label="Open in Console app" data-test="log-open" @click="openExternally">
        <ExternalLink />
      </MIconButton>
    </div>

    <p v-if="error" class="vm-logs__error" data-test="log-error">{{ error }}</p>
    <p v-else-if="!loading && !logs.length" class="vm-logs__empty" data-test="log-empty">
      No logs yet. QEMU writes one each time the VM starts; the newest
      {{ keepLogs }} are kept.
    </p>
    <template v-else-if="text !== null">
      <p v-if="truncated || hiddenLines" class="vm-logs__note">Showing the end of this log.</p>
      <pre class="vm-logs__text" tabindex="0" aria-label="Log text" data-test="log-text"><span
          v-for="line in lines"
          :key="line.n"
          class="vm-logs__line"
          :class="`vm-logs__line--${line.level}`"
        ><span class="vm-logs__n" aria-hidden="true">{{ line.n }}</span>{{ line.text }}</span
      ></pre>
      <p v-if="problemsOnly && !lines.length" class="vm-logs__empty">
        No warnings or errors in this log.
      </p>
    </template>
  </MCard>
</template>

<script lang="ts">
import { defineComponent, type PropType } from 'vue'
import { ClipboardCopy, ExternalLink, RefreshCw } from 'lucide-vue-next'
import { call, toApiError } from '../../api'
import { commands, type LogFile_Serialize } from '../../bindings'
import { copyText } from '../../format'
import { attempt } from '../../notify'
import { usePrefsStore } from '../../stores/prefs'
import { useToastsStore } from '../../stores/toasts'
import { useVmsStore, type RunState } from '../../stores/vms'
import MButton from '../ui/MButton.vue'
import MCard from '../ui/MCard.vue'
import MIconButton from '../ui/MIconButton.vue'
import MSelect from '../ui/MSelect.vue'
import MToggle from '../ui/MToggle.vue'
import { logLabel, logLines, MAX_LINES, type LogLine } from './logView'

/**
 * The VM's QEMU logs (one per start): pick one, read it with warnings and errors marked,
 * and copy a diagnostics report (host, configuration, end of the newest log).
 */
export default defineComponent({
  name: 'VmLogs',
  components: {
    ClipboardCopy,
    ExternalLink,
    MButton,
    MCard,
    MIconButton,
    MSelect,
    MToggle,
    RefreshCw,
  },
  props: {
    vmId: { type: String, required: true },
    state: { type: String as PropType<RunState>, required: true },
  },
  data() {
    return {
      logs: [] as LogFile_Serialize[],
      selected: '',
      text: null as string | null,
      truncated: false,
      problemsOnly: false,
      loading: false,
      copying: false,
      error: '',
    }
  },
  computed: {
    logOptions(): { value: string; label: string }[] {
      return this.logs.map((l, i) => ({
        value: l.name,
        label: logLabel(l.started, l.name, i === 0),
      }))
    },
    allLines(): LogLine[] {
      return this.text === null ? [] : logLines(this.text)
    },
    lines(): LogLine[] {
      return this.text === null ? [] : logLines(this.text, this.problemsOnly)
    },
    hiddenLines(): boolean {
      return !this.problemsOnly && this.allLines.length >= MAX_LINES
    },
    counts(): { error: number; warning: number } {
      const text = this.text ?? ''
      let error = 0
      let warning = 0
      for (const l of logLines(text, true)) {
        if (l.level === 'error') error++
        else warning++
      }
      return { error, warning }
    },
    keepLogs(): number {
      return usePrefsStore().prefs?.keep_logs ?? 5
    },
  },
  watch: {
    vmId() {
      void this.reload()
    },
    selected(name: string) {
      void this.readSelected(name)
    },
    /** A start writes a new log; a stop finishes one. */
    state(now: RunState) {
      if (now === 'running' || now === 'stopped' || now === 'crashed') void this.reload()
    },
  },
  mounted() {
    void this.reload()
  },
  methods: {
    async reload() {
      this.loading = true
      this.error = ''
      try {
        const keep = this.selected
        this.logs = await call(commands.vmLogs, this.vmId)
        const newest = this.logs[0]?.name ?? ''
        // Stay on the chosen older log; otherwise follow the newest.
        const next =
          keep && keep !== newest && this.logs.some((l) => l.name === keep) ? keep : newest
        if (next === this.selected) await this.readSelected(next)
        else this.selected = next
        if (!next) this.text = null
      } catch (error) {
        this.error = toApiError(error).message
      } finally {
        this.loading = false
      }
    },
    async readSelected(name: string) {
      if (!name) return
      try {
        const log = await call(commands.readVmLog, this.vmId, name)
        this.text = log.text
        this.truncated = log.truncated
        this.error = ''
      } catch (error) {
        this.error = toApiError(error).message
      }
    },
    async openExternally() {
      await attempt("Couldn't open the log", () => useVmsStore().openLog(this.vmId))
    },
    async copyDiagnostics() {
      this.copying = true
      const text = await attempt("Couldn't collect diagnostics", () =>
        call(commands.vmDiagnostics, this.vmId),
      )
      if (text) {
        await copyText(text)
        useToastsStore().push({
          kind: 'success',
          title: 'Diagnostics copied',
          message: 'Host details, this VM’s configuration and the end of its newest log.',
        })
      }
      this.copying = false
    },
  },
})
</script>

<style scoped>
.vm-logs__bar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-3);
  margin-bottom: var(--space-3);
}
.vm-logs__select {
  min-width: 220px;
}
.vm-logs__spacer {
  flex: 1;
}
.vm-logs__counts {
  display: flex;
  gap: var(--space-2);
  font-size: var(--text-sm);
}
.vm-logs__count--error {
  color: var(--danger);
}
.vm-logs__count--warning {
  color: var(--warning);
}
.vm-logs__text {
  max-height: 480px;
  margin: 0;
  padding: var(--space-3) 0;
  overflow: auto;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  background: var(--surface-sunken);
  font-family: var(--font-mono);
  font-size: var(--text-xs);
  line-height: 1.6;
  white-space: pre-wrap;
  word-break: break-all;
}
/* Two columns, so a wrapped line stays right of its number. */
.vm-logs__line {
  display: grid;
  grid-template-columns: 4.5em 1fr;
  padding: 0 var(--space-3) 0 0;
}
.vm-logs__n {
  padding-right: var(--space-3);
  color: var(--text-muted);
  text-align: right;
  user-select: none;
}
.vm-logs__line--meta {
  color: var(--text-muted);
}
.vm-logs__line--warning {
  background: var(--warning-soft);
}
.vm-logs__line--error {
  background: var(--danger-soft);
}
.vm-logs__line--error,
.vm-logs__line--warning {
  font-weight: var(--weight-medium);
}
.vm-logs__note,
.vm-logs__empty {
  margin: 0 0 var(--space-2);
  color: var(--text-muted);
  font-size: var(--text-sm);
}
.vm-logs__error {
  color: var(--danger);
}
</style>
