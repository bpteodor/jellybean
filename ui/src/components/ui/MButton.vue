<template>
  <button
    :type="type"
    class="m-button"
    :class="[`m-button--${variant}`, `m-button--${size}`, { 'm-button--block': block }]"
    :disabled="disabled || loading"
    :aria-busy="loading || undefined"
    @click="onClick"
  >
    <span v-if="loading" class="m-button__spinner" aria-hidden="true" />
    <slot name="icon" />
    <span v-if="$slots.default" class="m-button__label"><slot /></span>
  </button>
</template>

<script lang="ts">
import { defineComponent, type PropType } from 'vue'

export type ButtonVariant = 'primary' | 'secondary' | 'inverse' | 'ghost' | 'danger'
export type ButtonSize = 'sm' | 'md' | 'lg'

/** The app's push button. Variants: primary, secondary (default), ghost, danger. */
export default defineComponent({
  name: 'MButton',
  props: {
    variant: { type: String as PropType<ButtonVariant>, default: 'secondary' },
    size: { type: String as PropType<ButtonSize>, default: 'md' },
    type: { type: String as PropType<'button' | 'submit' | 'reset'>, default: 'button' },
    disabled: { type: Boolean, default: false },
    loading: { type: Boolean, default: false },
    block: { type: Boolean, default: false },
  },
  emits: {
    click: (event: MouseEvent) => event instanceof MouseEvent,
  },
  methods: {
    onClick(event: MouseEvent) {
      if (!this.disabled && !this.loading) this.$emit('click', event)
    },
  },
})
</script>

<style scoped>
.m-button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: var(--space-2);
  font: inherit;
  font-size: var(--text-base);
  font-weight: var(--weight-semibold);
  line-height: 1;
  border-radius: var(--radius-md);
  border: 1px solid transparent;
  cursor: pointer;
  white-space: nowrap;
  transition:
    background-color var(--duration-fast) var(--ease),
    border-color var(--duration-fast) var(--ease),
    color var(--duration-fast) var(--ease);
}
.m-button:focus-visible {
  outline: none;
  box-shadow: var(--focus-ring);
}
.m-button:disabled {
  opacity: 0.4;
  cursor: default;
}
.m-button--sm {
  height: 28px;
  padding: 0 var(--space-2);
  font-size: var(--text-sm);
}
.m-button--md {
  height: 34px;
  padding: 0 var(--space-3);
}
.m-button--lg {
  height: 40px;
  padding: 0 var(--space-5);
  font-size: var(--text-md);
}
.m-button--block {
  display: flex;
  width: 100%;
}
.m-button--primary {
  background-color: var(--accent);
  color: var(--accent-contrast);
}
.m-button--primary:not(:disabled):hover {
  background-color: var(--accent-hover);
}
.m-button--secondary {
  background: var(--surface-raised);
  color: var(--text);
  border-color: var(--border-strong);
}
/* The design system's second solid action: black in light, off-white in dark. */
.m-button--inverse {
  background-color: var(--inverse);
  color: var(--on-inverse);
}
.m-button--inverse:not(:disabled):hover {
  background-color: var(--ink-strong);
}
.m-button--secondary:not(:disabled):hover {
  background: var(--surface-hover);
}
.m-button--ghost {
  background: transparent;
  color: var(--text);
}
.m-button--ghost:not(:disabled):hover {
  background: var(--surface-hover);
}
.m-button--danger {
  /* Red is reserved for the main action and errors: a destructive confirm is both. */
  background-color: var(--primary);
  color: var(--on-primary);
}
.m-button--danger:not(:disabled):hover {
  background-color: var(--primary-hover);
}
.m-button :deep(svg) {
  width: 15px;
  height: 15px;
  flex: none;
}
.m-button__spinner {
  width: 12px;
  height: 12px;
  border-radius: 50%;
  border: 2px solid currentcolor;
  border-right-color: transparent;
  animation: m-spin 0.7s linear infinite;
}
@keyframes m-spin {
  to {
    transform: rotate(360deg);
  }
}
</style>
