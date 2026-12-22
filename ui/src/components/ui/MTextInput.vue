<template>
  <MField :label="label" :input-id="id" :hint="hint" :error="error">
    <input
      :id="id"
      ref="input"
      class="m-input m-text-input"
      :type="type"
      :value="modelValue"
      :placeholder="placeholder"
      :disabled="disabled"
      :maxlength="maxlength"
      :aria-invalid="error ? 'true' : undefined"
      :aria-label="label ? undefined : ariaLabel"
      @input="onInput"
      @keydown.enter="$emit('enter')"
    />
  </MField>
</template>

<script lang="ts">
import { defineComponent, type PropType } from 'vue'
import MField from './MField.vue'
import { uid } from './uid'

/** Single-line text input for `v-model`. */
export default defineComponent({
  name: 'MTextInput',
  components: { MField },
  props: {
    modelValue: { type: String, required: true },
    label: { type: String, default: '' },
    ariaLabel: { type: String, default: undefined },
    placeholder: { type: String, default: '' },
    hint: { type: String, default: '' },
    error: { type: String, default: '' },
    disabled: { type: Boolean, default: false },
    maxlength: { type: Number, default: undefined },
    type: { type: String as PropType<'text' | 'search'>, default: 'text' },
  },
  emits: {
    'update:modelValue': (value: string) => typeof value === 'string',
    enter: () => true,
  },
  data() {
    return { id: uid('text') }
  },
  methods: {
    onInput(event: Event) {
      this.$emit('update:modelValue', (event.target as HTMLInputElement).value)
    },
    focus() {
      ;(this.$refs.input as HTMLInputElement | undefined)?.focus()
    },
  },
})
</script>

<style src="./input.css"></style>
<style scoped>
.m-text-input {
  width: 100%;
}
</style>
