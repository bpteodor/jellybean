<template>
  <section class="crash" role="alert" data-test="crash-panel">
    <header class="crash__head">
      <TriangleAlert class="crash__icon" aria-hidden="true" />
      <div class="crash__text">
        <h2 class="crash__title">{{ name }} crashed</h2>
        <p class="crash__summary" data-test="crash-summary">{{ summary }}</p>
      </div>
    </header>
    <pre v-if="lines.length" class="crash__log" data-test="crash-log">{{ lines.join('\n') }}</pre>
    <p v-else class="crash__summary">QEMU wrote nothing to its log.</p>
    <footer class="crash__actions">
      <MButton size="sm" data-test="crash-open-log" @click="$emit('open-log')">
        <template #icon><FileText /></template>
        Open full log
      </MButton>
      <MButton size="sm" variant="ghost" data-test="crash-copy" @click="copy">
        <template #icon><Check v-if="copied" /><Copy v-else /></template>
        {{ copied ? 'Copied' : 'Copy' }}
      </MButton>
    </footer>
  </section>
</template>

<script lang="ts">
import { defineComponent, type PropType } from 'vue'
import { Check, Copy, FileText, TriangleAlert } from 'lucide-vue-next'
import { copyText } from '../../format'
import MButton from '../ui/MButton.vue'

/** Why QEMU stopped: exit code (or "killed") and the end of its log, with Open log and Copy. */
export default defineComponent({
  name: 'VmCrashPanel',
  components: { Check, Copy, FileText, MButton, TriangleAlert },
  props: {
    name: { type: String, required: true },
    /** Exit code; null when QEMU was killed by a signal. */
    code: { type: Number as PropType<number | null>, default: null },
    lines: { type: Array as PropType<string[]>, default: () => [] },
  },
  emits: ['open-log'],
  data() {
    return { copied: false }
  },
  computed: {
    summary(): string {
      return this.code === null
        ? 'QEMU was killed by a signal (for example from Activity Monitor). The last lines of its log:'
        : `QEMU stopped with exit code ${this.code}. The last lines of its log:`
    },
  },
  methods: {
    async copy() {
      await copyText(`${this.name}: ${this.summary}\n\n${this.lines.join('\n')}\n`)
      this.copied = true
      setTimeout(() => (this.copied = false), 1500)
    },
  },
})
</script>

<style scoped>
.crash {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
  padding: var(--space-4) var(--space-5);
  border: 1px solid color-mix(in srgb, var(--danger) 35%, transparent);
  border-radius: var(--radius);
  background: var(--danger-soft);
}
.crash__head {
  display: flex;
  gap: var(--space-3);
}
.crash__icon {
  flex: none;
  width: 20px;
  height: 20px;
  margin-top: 2px;
  color: var(--danger);
}
.crash__title {
  margin: 0;
  font-size: var(--text-md);
  font-weight: var(--weight-semibold);
}
.crash__summary {
  margin: 2px 0 0;
  font-size: var(--text-sm);
  color: var(--text-muted);
}
.crash__log {
  margin: 0;
  max-height: 220px;
  overflow: auto;
  padding: var(--space-3);
  border-radius: var(--radius-md);
  background: #141417;
  color: #e8c4c4;
  font-family: var(--font-mono);
  font-size: 12px;
  line-height: 1.45;
  white-space: pre-wrap;
  word-break: break-all;
}
.crash__actions {
  display: flex;
  gap: var(--space-2);
}
</style>
