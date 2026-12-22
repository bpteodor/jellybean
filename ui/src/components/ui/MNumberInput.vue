<template>
  <MField :label="label" :input-id="id" :hint="hint" :error="error">
    <input
      :id="id"
      class="m-input m-number-input"
      type="number"
      inputmode="numeric"
      :value="modelValue"
      :min="min"
      :max="max"
      :step="step"
      :disabled="disabled"
      :aria-invalid="error ? 'true' : undefined"
      :aria-label="label ? undefined : ariaLabel"
      @input="onInput"
      @blur="onBlur"
    />
    <span v-if="unit" class="m-number-input__unit">{{ unit }}</span>
  </MField>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import MField from './MField.vue'
import { uid } from './uid'

/**
 * Whole-number input for `v-model`. Typing emits every valid whole number; empty or invalid text
 * emits nothing. On blur the value is clamped to min/max and the field shows the model value again.
 */
export default defineComponent({
  name: 'MNumberInput',
  components: { MField },
  props: {
    modelValue: { type: Number, required: true },
    label: { type: String, default: '' },
    ariaLabel: { type: String, default: undefined },
    unit: { type: String, default: '' },
    min: { type: Number, default: undefined },
    max: { type: Number, default: undefined },
    step: { type: Number, default: 1 },
    hint: { type: String, default: '' },
    error: { type: String, default: '' },
    disabled: { type: Boolean, default: false },
  },
  emits: {
    'update:modelValue': (value: number) => Number.isFinite(value),
  },
  data() {
    return { id: uid('number') }
  },
  methods: {
    onInput(event: Event) {
      const value = Number.parseInt((event.target as HTMLInputElement).value, 10)
      if (Number.isFinite(value)) this.$emit('update:modelValue', value)
    },
    onBlur(event: Event) {
      const input = event.target as HTMLInputElement
      const clamped = this.clamp(this.modelValue)
      if (clamped !== this.modelValue) this.$emit('update:modelValue', clamped)
      input.value = String(clamped)
    },
    clamp(value: number): number {
      let v = value
      if (this.min !== undefined && v < this.min) v = this.min
      if (this.max !== undefined && v > this.max) v = this.max
      return v
    },
  },
})
</script>

<style src="./input.css"></style>
<style scoped>
.m-number-input {
  width: 96px;
}
.m-number-input__unit {
  font-size: var(--text-sm);
  color: var(--text-muted);
}
</style>
