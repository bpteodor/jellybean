<template>
  <div class="m-field" :class="{ 'm-field--inline': inline }">
    <label v-if="label" class="m-field__label" :for="inputId">{{ label }}</label>
    <div class="m-field__control"><slot /></div>
    <p v-if="error" class="m-field__error" role="alert">{{ error }}</p>
    <p v-else-if="hint" class="m-field__hint">{{ hint }}</p>
  </div>
</template>

<script lang="ts">
import { defineComponent } from 'vue'

/** Label + control + hint/error layout shared by the form inputs. */
export default defineComponent({
  name: 'MField',
  props: {
    label: { type: String, default: '' },
    inputId: { type: String, default: undefined },
    hint: { type: String, default: '' },
    error: { type: String, default: '' },
    inline: { type: Boolean, default: false },
  },
})
</script>

<style scoped>
.m-field {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
  min-width: 0;
}
.m-field--inline {
  flex-direction: row;
  align-items: center;
  gap: var(--space-3);
}
.m-field__label {
  font-size: var(--text-sm);
  font-weight: var(--weight-medium);
  color: var(--text-muted);
}
.m-field__control {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}
.m-field__hint,
.m-field__error {
  margin: 0;
  font-size: var(--text-xs);
  color: var(--text-muted);
}
.m-field__error {
  color: var(--danger);
}
</style>
