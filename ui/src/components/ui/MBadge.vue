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
/* The design system's Tag: a small JetBrains Mono pill. Earth fills on surfaces; never red —
   errors use a red outline instead. */
.m-badge {
  --badge-fg: var(--on-sand);
  --badge-bg: var(--sand);
  --badge-border: transparent;
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
  height: 20px;
  padding: 0 8px;
  border: 1px solid var(--badge-border);
  border-radius: var(--radius-full);
  font-family: var(--font-mono);
  font-size: var(--text-xs);
  font-weight: var(--weight-medium);
  line-height: 1;
  white-space: nowrap;
  color: var(--badge-fg);
  background: var(--badge-bg);
}
.m-badge :deep(svg) {
  width: 12px;
  height: 12px;
}
.m-badge--accent {
  --badge-fg: var(--on-inverse);
  --badge-bg: var(--inverse);
}
.m-badge--arm {
  --badge-fg: var(--on-earth);
  --badge-bg: var(--terracotta);
}
.m-badge--x86 {
  --badge-fg: var(--on-earth);
  --badge-bg: var(--bark);
}
.m-badge--success {
  --badge-fg: var(--on-earth);
  --badge-bg: var(--moss);
}
.m-badge--warning {
  --badge-fg: var(--on-ochre);
  --badge-bg: var(--ochre);
}
.m-badge--danger {
  --badge-fg: var(--link);
  --badge-bg: transparent;
  --badge-border: var(--link);
}
/* Kept for API compatibility: every tone is already a solid tag. */
.m-badge--solid {
  font-weight: var(--weight-medium);
}
</style>
