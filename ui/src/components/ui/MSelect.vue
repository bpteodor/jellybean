<template>
  <MField :label="label" :input-id="id" :hint="hint" :error="error">
    <select
      :id="id"
      class="m-input m-select"
      :disabled="disabled"
      :aria-label="label ? undefined : ariaLabel"
      @change="onChange"
    >
      <option
        v-for="(option, index) in options"
        :key="index"
        :value="index"
        :selected="option.value === modelValue"
        :disabled="option.disabled"
      >
        {{ option.label }}
      </option>
    </select>
  </MField>
</template>

<script lang="ts">
import { defineComponent, type PropType } from 'vue'
import MField from './MField.vue'
import { uid } from './uid'

export interface SelectOption {
  value: string | number
  label: string
  disabled?: boolean
}

/** Native select for `v-model`; option values may be strings or numbers and keep their type. */
export default defineComponent({
  name: 'MSelect',
  components: { MField },
  props: {
    modelValue: { type: [String, Number], required: true },
    options: { type: Array as PropType<SelectOption[]>, required: true },
    label: { type: String, default: '' },
    ariaLabel: { type: String, default: undefined },
    hint: { type: String, default: '' },
    error: { type: String, default: '' },
    disabled: { type: Boolean, default: false },
  },
  emits: {
    'update:modelValue': (value: string | number) =>
      typeof value === 'string' || typeof value === 'number',
  },
  data() {
    return { id: uid('select') }
  },
  methods: {
    onChange(event: Event) {
      const index = Number((event.target as HTMLSelectElement).value)
      const option = this.options[index]
      if (option) this.$emit('update:modelValue', option.value)
    },
  },
})
</script>

<style src="./input.css"></style>
<style scoped>
.m-select {
  padding-right: var(--space-6);
  min-width: 120px;
}
</style>
