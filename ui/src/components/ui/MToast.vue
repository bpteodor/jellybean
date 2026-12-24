<template>
  <div class="m-toast" :class="`m-toast--${kind}`" :role="kind === 'error' ? 'alert' : 'status'">
    <BeanIcon class="m-toast__bean" :size="22" data-test="toast-bean" />
    <div class="m-toast__body">
      <p class="m-toast__title">{{ title }}</p>
      <p v-if="message || tag" class="m-toast__message">
        <span v-if="tag" class="m-toast__tag" data-test="toast-tag">{{ tag }}</span>
        {{ message }}
      </p>
    </div>
    <button type="button" class="m-toast__close" aria-label="Dismiss" @click="$emit('dismiss')">
      ×
    </button>
  </div>
</template>

<script lang="ts">
import { defineComponent, type PropType } from 'vue'
import type { ToastKind } from '../../stores/toasts'
import BeanIcon from '../art/BeanIcon.vue'

/** One notification card. Usually rendered by `MToastStack` from the `toasts` store. */
export default defineComponent({
  name: 'MToast',
  components: { BeanIcon },
  props: {
    kind: { type: String as PropType<ToastKind>, default: 'info' },
    title: { type: String, required: true },
    message: { type: String, default: '' },
    tag: { type: String, default: '' },
  },
  emits: {
    dismiss: () => true,
  },
})
</script>

<style scoped>
.m-toast {
  /* Info is neutral: red is kept for the main action and errors. */
  --toast-tone: var(--ink-muted);
  display: flex;
  align-items: flex-start;
  gap: var(--space-3);
  width: 340px;
  padding: var(--space-3);
  overflow: hidden;
  background: var(--surface-raised);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  box-shadow: var(--shadow-lg);
  pointer-events: auto;
}
.m-toast--success {
  --toast-tone: var(--success);
}
.m-toast--warning {
  --toast-tone: var(--warning);
}
.m-toast--error {
  --toast-tone: var(--danger);
}
/* The kind's colour, as a jellybean beside the title. */
.m-toast__bean {
  margin-top: 1px;
  color: var(--toast-tone);
}
.m-toast__body {
  flex: 1;
  min-width: 0;
}
.m-toast__title {
  margin: 0;
  font-size: var(--text-base);
  font-weight: var(--weight-semibold);
}
.m-toast__message {
  margin: 2px 0 0;
  font-size: var(--text-sm);
  color: var(--text-muted);
  overflow-wrap: anywhere;
  white-space: pre-line;
}
.m-toast__tag {
  display: inline-block;
  margin-right: var(--space-1);
  padding: 0 6px;
  border-radius: var(--radius-full);
  background: color-mix(in srgb, var(--toast-tone) 16%, transparent);
  color: var(--toast-tone);
  font-size: var(--text-xs);
  font-weight: var(--weight-semibold);
}
.m-toast__close {
  border: none;
  background: transparent;
  color: var(--text-muted);
  font-size: 18px;
  line-height: 1;
  cursor: pointer;
  padding: 0 var(--space-1);
  border-radius: var(--radius-sm);
}
.m-toast__close:hover {
  color: var(--text);
  background: var(--surface-hover);
}
</style>
