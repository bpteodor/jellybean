<template>
  <section
    class="m-card"
    :class="[`m-card--pad-${padding}`, { 'm-card--interactive': interactive }]"
  >
    <header v-if="title || $slots.header || $slots.actions" class="m-card__header">
      <slot name="header">
        <h3 class="m-card__title">{{ title }}</h3>
      </slot>
      <div v-if="$slots.actions" class="m-card__actions"><slot name="actions" /></div>
    </header>
    <slot />
  </section>
</template>

<script lang="ts">
import { defineComponent, type PropType } from 'vue'

/** A rounded (12 px) surface with an optional title row. */
export default defineComponent({
  name: 'MCard',
  props: {
    title: { type: String, default: '' },
    padding: { type: String as PropType<'none' | 'sm' | 'md' | 'lg'>, default: 'md' },
    interactive: { type: Boolean, default: false },
  },
})
</script>

<style scoped>
.m-card {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  box-shadow: var(--shadow-sm);
  min-width: 0;
}
.m-card--pad-none {
  padding: 0;
}
.m-card--pad-sm {
  padding: var(--space-3);
}
.m-card--pad-md {
  padding: var(--space-4) var(--space-5);
}
.m-card--pad-lg {
  padding: var(--space-6);
}
.m-card--interactive {
  cursor: pointer;
  transition: box-shadow var(--duration) var(--ease);
}
.m-card--interactive:hover {
  box-shadow: var(--shadow-md);
}
.m-card__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  margin-bottom: var(--space-3);
}
.m-card__title {
  margin: 0;
  font-size: var(--text-md);
  font-weight: var(--weight-semibold);
}
.m-card__actions {
  display: flex;
  gap: var(--space-2);
}
</style>
