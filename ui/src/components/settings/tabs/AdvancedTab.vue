<template>
  <div v-if="draft" class="tab">
    <section class="tab__readonly">
      <div class="advanced__head">
        <h2 class="tab__label">QEMU command line</h2>
        <span class="advanced__actions">
          <MButton
            size="sm"
            variant="ghost"
            :loading="loading"
            data-test="preview-refresh"
            @click="load"
          >
            <template #icon><RefreshCw /></template>
            Refresh
          </MButton>
          <MButton size="sm" :disabled="!command" data-test="preview-copy" @click="copy">
            <template #icon><Copy /></template>
            {{ copied ? 'Copied' : 'Copy' }}
          </MButton>
        </span>
      </div>
      <span class="tab__hint">
        What the VM would start with, unsaved changes included<template v-if="accelText">
          · {{ accelText }}</template
        >. Read-only: change the settings in the other tabs.
      </span>
      <pre
        v-if="command"
        class="advanced__command"
        tabindex="0"
        aria-label="QEMU command line"
        data-test="preview"
        >{{ command }}</pre>
      <p v-else-if="error" class="advanced__error" role="alert" data-test="preview-error">
        {{ error }}
      </p>
      <p v-else class="tab__empty">Building the command…</p>
    </section>
  </div>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapState } from 'pinia'
import { Copy, RefreshCw } from 'lucide-vue-next'
import { call, toApiError } from '../../../api'
import { commands, type AccelChoice } from '../../../bindings'
import { formatCommand } from '../../../shellQuote'
import { useSettingsStore } from '../../../stores/settings'
import MButton from '../../ui/MButton.vue'

/** A read-only dry run of the QEMU command, kept current as settings change. */
export default defineComponent({
  name: 'AdvancedTab',
  components: { Copy, MButton, RefreshCw },
  data() {
    return {
      command: '',
      accel: null as AccelChoice | null,
      error: null as string | null,
      loading: false,
      copied: false,
      timer: undefined as ReturnType<typeof setTimeout> | undefined,
      /** Answers to older requests are dropped. */
      request: 0,
    }
  },
  computed: {
    ...mapState(useSettingsStore, ['draft']),
    draftJson(): string {
      return JSON.stringify(this.draft)
    },
    accelText(): string {
      const a = this.accel
      if (!a) return ''
      return a.native ? `native · ${a.accel}` : `emulated · ${a.accel}`
    },
  },
  watch: {
    draftJson() {
      clearTimeout(this.timer)
      this.timer = setTimeout(() => void this.load(), 300)
    },
  },
  mounted() {
    void this.load()
  },
  beforeUnmount() {
    clearTimeout(this.timer)
  },
  methods: {
    async load() {
      if (!this.draft) return
      const request = ++this.request
      this.loading = true
      try {
        const preview = await call(commands.qemuCommandPreview, this.draft)
        if (request !== this.request) return
        this.command = formatCommand(preview.binary, preview.args)
        this.accel = preview.accel
        this.error = null
      } catch (error) {
        if (request !== this.request) return
        this.command = ''
        this.accel = null
        this.error = toApiError(error).message
      } finally {
        if (request === this.request) this.loading = false
      }
    },
    async copy() {
      try {
        await navigator.clipboard.writeText(this.command)
        this.copied = true
        setTimeout(() => (this.copied = false), 1500)
      } catch {
        this.error = 'Could not copy to the clipboard.'
      }
    },
  },
})
</script>

<style src="./tab.css" scoped></style>
<style scoped>
.tab {
  max-width: none;
}
.advanced__head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
}
.advanced__actions {
  display: flex;
  gap: var(--space-2);
}
.advanced__command {
  margin: var(--space-2) 0 0;
  padding: var(--space-3) var(--space-4);
  overflow: auto;
  max-height: 360px;
  border-radius: var(--radius-sm);
  background: var(--panel);
  color: var(--panel-text);
  font-family: var(--font-mono);
  font-size: var(--text-sm);
  line-height: 1.6;
  white-space: pre;
  user-select: text;
}
.advanced__command:focus-visible {
  outline: none;
  box-shadow: var(--focus-ring);
}
.advanced__error {
  margin: 0;
  color: var(--danger);
}
</style>
