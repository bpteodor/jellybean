<template>
  <Teleport to="body">
    <div v-if="open" class="m-dialog__overlay" @mousedown.self="onBackdrop">
      <div
        ref="panel"
        class="m-dialog"
        :class="`m-dialog--${size}`"
        role="dialog"
        aria-modal="true"
        :aria-labelledby="title ? titleId : undefined"
        tabindex="-1"
        @keydown.esc.stop="requestClose"
        @keydown.tab="trapTab"
      >
        <!-- Plain divs: a <header>/<footer> in a dialog would count as page landmarks. -->
        <div v-if="title" class="m-dialog__header">
          <h2 :id="titleId" class="m-dialog__title">{{ title }}</h2>
        </div>
        <div class="m-dialog__body"><slot /></div>
        <div v-if="$slots.footer" class="m-dialog__footer"><slot name="footer" /></div>
      </div>
    </div>
  </Teleport>
</template>

<script lang="ts">
import { defineComponent, type PropType } from 'vue'
import { uid } from './uid'

const FOCUSABLE =
  'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])'

/**
 * Modal dialog for `v-model:open`. Esc and a backdrop click ask to close (unless `persistent`);
 * Tab stays inside; focus moves in on open and back to the previous element on close.
 */
export default defineComponent({
  name: 'MDialog',
  props: {
    open: { type: Boolean, required: true },
    title: { type: String, default: '' },
    size: { type: String as PropType<'sm' | 'md' | 'lg'>, default: 'md' },
    persistent: { type: Boolean, default: false },
  },
  emits: {
    'update:open': (value: boolean) => typeof value === 'boolean',
    close: () => true,
    /** Esc or a backdrop click on a persistent dialog. */
    dismiss: () => true,
  },
  data() {
    return { titleId: uid('dialog-title'), returnFocus: null as HTMLElement | null }
  },
  watch: {
    open: {
      immediate: true,
      handler(open: boolean) {
        if (open) {
          this.returnFocus = document.activeElement as HTMLElement | null
          void this.$nextTick(() => this.focusFirst())
        } else {
          this.returnFocus?.focus?.()
          this.returnFocus = null
        }
      },
    },
  },
  methods: {
    focusables(): HTMLElement[] {
      const panel = this.$refs.panel as HTMLElement | undefined
      return panel ? Array.from(panel.querySelectorAll<HTMLElement>(FOCUSABLE)) : []
    },
    focusFirst() {
      const panel = this.$refs.panel as HTMLElement | undefined
      const preferred = panel?.querySelector<HTMLElement>('[autofocus], [data-autofocus]')
      ;(preferred ?? this.focusables()[0] ?? panel)?.focus()
    },
    trapTab(event: KeyboardEvent) {
      const items = this.focusables()
      if (items.length === 0) {
        event.preventDefault()
        return
      }
      const first = items[0]!
      const last = items[items.length - 1]!
      if (event.shiftKey && document.activeElement === first) {
        event.preventDefault()
        last.focus()
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault()
        first.focus()
      }
    },
    onBackdrop() {
      this.requestClose()
    },
    requestClose() {
      // A persistent dialog stays open; its owner may ask first (e.g. "Discard changes?").
      if (this.persistent) {
        this.$emit('dismiss')
        return
      }
      this.$emit('update:open', false)
      this.$emit('close')
    },
  },
})
</script>

<style scoped>
.m-dialog__overlay {
  position: fixed;
  inset: 0;
  z-index: var(--z-dialog);
  display: flex;
  align-items: center;
  justify-content: center;
  padding: var(--space-6);
  background: var(--overlay);
  animation: m-fade var(--duration) var(--ease);
}
.m-dialog {
  display: flex;
  flex-direction: column;
  max-height: 100%;
  width: 100%;
  background: var(--surface-raised);
  color: var(--text);
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
  box-shadow: var(--shadow-lg);
  animation: m-pop var(--duration) var(--ease);
}
.m-dialog:focus {
  outline: none;
}
.m-dialog--sm {
  max-width: 380px;
}
.m-dialog--md {
  max-width: 520px;
}
.m-dialog--lg {
  max-width: 760px;
}
.m-dialog__header {
  padding: var(--space-5) var(--space-6) 0;
}
.m-dialog__title {
  margin: 0;
  font-size: var(--text-lg);
  font-weight: var(--weight-semibold);
}
.m-dialog__body {
  padding: var(--space-4) var(--space-6);
  overflow: auto;
  font-size: var(--text-base);
}
.m-dialog__footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--space-2);
  padding: var(--space-3) var(--space-6) var(--space-5);
}
@keyframes m-fade {
  from {
    opacity: 0;
  }
}
@keyframes m-pop {
  from {
    opacity: 0;
    transform: scale(0.97);
  }
}
</style>
