<template>
  <button
    type="button"
    class="m-icon-button"
    :class="[`m-icon-button--${size}`, { 'm-icon-button--active': active }]"
    :disabled="disabled"
    :aria-label="label"
    :aria-pressed="toggle ? active : undefined"
    :title="label"
    @click="onClick"
  >
    <slot />
  </button>
</template>

<script lang="ts">
import { defineComponent, type PropType } from 'vue'

/** A square, borderless button holding one icon. `label` is required for screen readers. */
export default defineComponent({
  name: 'MIconButton',
  props: {
    label: { type: String, required: true },
    size: { type: String as PropType<'sm' | 'md' | 'lg'>, default: 'md' },
    disabled: { type: Boolean, default: false },
    active: { type: Boolean, default: false },
    /** Expose `active` as aria-pressed (for toggle buttons). */
    toggle: { type: Boolean, default: false },
  },
  emits: {
    click: (event: MouseEvent) => event instanceof MouseEvent,
  },
  methods: {
    onClick(event: MouseEvent) {
      if (!this.disabled) this.$emit('click', event)
    },
  },
})
</script>

<style scoped>
.m-icon-button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  padding: 0;
  border: none;
  border-radius: var(--radius-md);
  background: transparent;
  color: var(--text-muted);
  cursor: pointer;
  transition:
    background var(--duration-fast) var(--ease),
    color var(--duration-fast) var(--ease);
}
.m-icon-button:not(:disabled):hover {
  background: var(--surface-hover);
  color: var(--text);
}
.m-icon-button--active {
  background: var(--surface-active);
  color: var(--text);
}
.m-icon-button:focus-visible {
  outline: none;
  box-shadow: var(--focus-ring);
}
.m-icon-button:disabled {
  opacity: 0.4;
  cursor: default;
}
.m-icon-button--sm {
  width: 24px;
  height: 24px;
}
.m-icon-button--md {
  width: 30px;
  height: 30px;
}
.m-icon-button--lg {
  width: 38px;
  height: 38px;
}
.m-icon-button :deep(svg) {
  width: 16px;
  height: 16px;
}
.m-icon-button--lg :deep(svg) {
  width: 20px;
  height: 20px;
}
</style>
