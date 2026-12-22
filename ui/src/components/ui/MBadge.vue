<template>
  <span class="m-badge" :class="[`m-badge--${tone}`, { 'm-badge--solid': solid }]">
    <slot name="icon" />
    <slot />
  </span>
</template>

<script lang="ts">
import { defineComponent, type PropType } from 'vue'

export type BadgeTone = 'neutral' | 'accent' | 'arm' | 'x86' | 'success' | 'warning' | 'danger'

/** A small rounded label. `arm` and `x86` use the architecture accent colours. */
export default defineComponent({
  name: 'MBadge',
  props: {
    tone: { type: String as PropType<BadgeTone>, default: 'neutral' },
    solid: { type: Boolean, default: false },
  },
})
</script>

<style scoped>
.m-badge {
  --badge-fg: var(--text-muted);
  --badge-bg: var(--surface-sunken);
  --badge-solid: var(--n-600);
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
  height: 20px;
  padding: 0 var(--space-2);
  border-radius: var(--radius-full);
  font-size: var(--text-xs);
  font-weight: var(--weight-semibold);
  letter-spacing: 0.01em;
  white-space: nowrap;
  color: var(--badge-fg);
  background: var(--badge-bg);
}
.m-badge :deep(svg) {
  width: 12px;
  height: 12px;
}
.m-badge--accent {
  --badge-fg: var(--accent);
  --badge-bg: var(--accent-soft);
  --badge-solid: var(--accent);
}
.m-badge--arm {
  --badge-fg: var(--accent-arm-text);
  --badge-bg: var(--accent-arm-soft);
  --badge-solid: var(--accent-arm);
}
.m-badge--x86 {
  --badge-fg: var(--accent-x86-text);
  --badge-bg: var(--accent-x86-soft);
  --badge-solid: var(--accent-x86);
}
.m-badge--success {
  --badge-fg: var(--success);
  --badge-bg: var(--success-soft);
  --badge-solid: var(--success);
}
.m-badge--warning {
  --badge-fg: var(--warning);
  --badge-bg: var(--warning-soft);
  --badge-solid: var(--warning);
}
.m-badge--danger {
  --badge-fg: var(--danger);
  --badge-bg: var(--danger-soft);
  --badge-solid: var(--danger);
}
.m-badge--solid {
  color: #fff;
  background: var(--badge-solid);
}
</style>
