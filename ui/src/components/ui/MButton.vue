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

export type ButtonVariant = 'primary' | 'secondary' | 'ghost' | 'danger'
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
  font-weight: var(--weight-medium);
  line-height: 1;
  /* Bean-round ends. */
  border-radius: var(--radius-full);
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
  opacity: 0.45;
  filter: saturate(0.35);
  cursor: default;
}
.m-button--sm {
  height: 26px;
  padding: 0 var(--space-2);
  font-size: var(--text-sm);
}
.m-button--md {
  height: 32px;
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
.m-button--primary,
.m-button--danger {
  /* Candy shine: a light top half and a thin inner highlight. */
  background-image: linear-gradient(to bottom, rgb(255 255 255 / 20%), rgb(255 255 255 / 0%) 60%);
  box-shadow:
    inset 0 1px 0 rgb(255 255 255 / 35%),
    var(--shadow-sm);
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
  box-shadow: var(--shadow-sm);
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
  background-color: var(--danger);
  color: var(--danger-contrast);
}
.m-button--danger:not(:disabled):hover {
  background-color: var(--danger-hover);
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
