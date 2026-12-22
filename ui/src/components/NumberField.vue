<template>
  <label class="field">
    <span class="label">{{ label }}</span>
    <span class="input">
      <input
        type="number"
        :value="modelValue"
        :min="min"
        :max="max"
        :step="step"
        :data-test="testId"
        @input="onInput"
      />
      <span v-if="unit" class="unit">{{ unit }}</span>
    </span>
  </label>
</template>

<script lang="ts">
import { defineComponent } from 'vue'

/** A labelled whole-number input for `v-model`. Empty or invalid input emits nothing. */
export default defineComponent({
  name: 'NumberField',
  props: {
    modelValue: { type: Number, required: true },
    label: { type: String, required: true },
    unit: { type: String, default: '' },
    min: { type: Number, default: undefined },
    max: { type: Number, default: undefined },
    step: { type: Number, default: 1 },
    testId: { type: String, default: undefined },
  },
  emits: {
    'update:modelValue': (value: number) => Number.isFinite(value),
  },
  methods: {
    onInput(event: Event) {
      const value = Number.parseInt((event.target as HTMLInputElement).value, 10)
      if (Number.isFinite(value)) this.$emit('update:modelValue', value)
    },
  },
})
</script>

<style scoped>
.field {
  display: flex;
  flex-direction: column;
  gap: 4px;
  font-size: 12px;
}
.label {
  color: var(--muted);
}
.input {
  display: flex;
  align-items: center;
  gap: 6px;
}
input {
  font: inherit;
  font-size: 13px;
  width: 90px;
  padding: 4px 6px;
  border-radius: 6px;
  border: 1px solid var(--border);
  background: var(--bg);
  color: var(--text);
}
.unit {
  color: var(--muted);
}
</style>
