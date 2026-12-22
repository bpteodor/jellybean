<template>
  <div class="m-empty" :class="{ 'm-empty--compact': compact }">
    <div v-if="$slots.art" class="m-empty__art"><slot name="art" /></div>
    <h2 class="m-empty__title">{{ title }}</h2>
    <p v-if="description || $slots.default" class="m-empty__text">
      <slot>{{ description }}</slot>
    </p>
    <div v-if="$slots.actions" class="m-empty__actions"><slot name="actions" /></div>
  </div>
</template>

<script lang="ts">
import { defineComponent } from 'vue'

/** Centered illustration, title, text and actions for screens with nothing to show yet. */
export default defineComponent({
  name: 'MEmptyState',
  props: {
    title: { type: String, required: true },
    description: { type: String, default: '' },
    compact: { type: Boolean, default: false },
  },
})
</script>

<style scoped>
.m-empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: var(--space-3);
  padding: var(--space-12) var(--space-6);
  text-align: center;
}
.m-empty--compact {
  padding: var(--space-6) var(--space-4);
}
.m-empty__art {
  color: var(--text-faint);
  margin-bottom: var(--space-2);
}
.m-empty__title {
  margin: 0;
  font-size: var(--text-xl);
  font-weight: var(--weight-semibold);
}
.m-empty--compact .m-empty__title {
  font-size: var(--text-lg);
}
.m-empty__text {
  margin: 0;
  max-width: 420px;
  color: var(--text-muted);
}
.m-empty__actions {
  display: flex;
  gap: var(--space-2);
  margin-top: var(--space-2);
}
</style>
