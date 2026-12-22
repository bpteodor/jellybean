<template>
  <label class="m-toggle" :class="{ 'm-toggle--disabled': disabled }">
    <button
      type="button"
      role="switch"
      class="m-toggle__track"
      :class="{ 'm-toggle__track--on': modelValue }"
      :aria-checked="modelValue"
      :aria-label="label ? undefined : ariaLabel"
      :disabled="disabled"
      @click="toggle"
    >
      <span class="m-toggle__thumb" />
    </button>
    <span v-if="label" class="m-toggle__label" @click.prevent="toggle">{{ label }}</span>
  </label>
</template>

<script lang="ts">
import { defineComponent } from 'vue'

/** On/off switch for `v-model` (a boolean). */
export default defineComponent({
  name: 'MToggle',
  props: {
    modelValue: { type: Boolean, required: true },
    label: { type: String, default: '' },
    ariaLabel: { type: String, default: undefined },
    disabled: { type: Boolean, default: false },
  },
  emits: {
    'update:modelValue': (value: boolean) => typeof value === 'boolean',
  },
  methods: {
    toggle() {
      if (!this.disabled) this.$emit('update:modelValue', !this.modelValue)
    },
  },
})
</script>

<style scoped>
.m-toggle {
  display: inline-flex;
  align-items: center;
  gap: var(--space-2);
  font-size: var(--text-base);
  cursor: pointer;
}
.m-toggle--disabled {
  opacity: 0.5;
  cursor: default;
}
.m-toggle__track {
  position: relative;
  width: 34px;
  height: 20px;
  padding: 0;
  border: none;
  border-radius: var(--radius-full);
  background: var(--n-300);
  cursor: inherit;
  transition: background var(--duration) var(--ease);
}
.m-toggle__track--on {
  background: var(--accent);
}
.m-toggle__track:focus-visible {
  outline: none;
  box-shadow: var(--focus-ring);
}
.m-toggle__thumb {
  position: absolute;
  top: 2px;
  left: 2px;
  width: 16px;
  height: 16px;
  border-radius: 50%;
  background: #fff;
  box-shadow: var(--shadow-sm);
  transition: transform var(--duration) var(--ease);
}
.m-toggle__track--on .m-toggle__thumb {
  transform: translateX(14px);
}
</style>
