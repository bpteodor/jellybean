<template>
  <div role="radiogroup" :aria-label="ariaLabel" class="icon-picker" @keydown="onRadioKeys">
    <button
      v-for="icon in icons"
      :key="icon"
      type="button"
      role="radio"
      class="icon-picker__item"
      :class="{ 'icon-picker__item--selected': current === icon }"
      :aria-checked="current === icon ? 'true' : 'false'"
      :aria-label="labels[icon]"
      :title="labels[icon]"
      :disabled="disabled"
      :data-test="`icon-${icon}`"
      @click="pick(icon)"
    >
      <OsIcon :os="os" :icon="icon" :size="size" />
    </button>
  </div>
</template>

<script lang="ts">
import { onRadioGroupKeydown } from '../ui/radioGroup'
import { defineComponent, type PropType } from 'vue'
import type { OsKind } from '../../bindings'
import OsIcon from './OsIcon.vue'
import { OS_ICON_LABEL, OS_ICONS, osIconName, type OsIconName } from './osIcons'

/**
 * Picks one of the built-in OS marks. The OS's own mark is stored as `null`, so the icon
 * keeps following the OS until another one is picked.
 */
export default defineComponent({
  name: 'IconPicker',
  components: { OsIcon },
  props: {
    modelValue: { type: String as PropType<string | null>, default: null },
    os: { type: String as PropType<OsKind>, required: true },
    size: { type: Number, default: 32 },
    disabled: { type: Boolean, default: false },
    ariaLabel: { type: String, default: 'Icon' },
  },
  emits: {
    'update:modelValue': (value: string | null) => value === null || typeof value === 'string',
  },
  data() {
    return { icons: [...OS_ICONS], labels: OS_ICON_LABEL }
  },
  computed: {
    current(): OsIconName {
      return osIconName(this.os, this.modelValue)
    },
  },
  methods: {
    onRadioKeys: onRadioGroupKeydown,
    pick(icon: OsIconName) {
      this.$emit('update:modelValue', icon === osIconName(this.os, null) ? null : icon)
    },
  },
})
</script>

<style scoped>
.icon-picker {
  display: flex;
  gap: var(--space-2);
}
.icon-picker__item {
  display: inline-flex;
  padding: 2px;
  border: 1px solid transparent;
  border-radius: var(--radius-sm);
  background: transparent;
  cursor: pointer;
}
.icon-picker__item:disabled {
  opacity: 0.5;
  cursor: default;
}
.icon-picker__item:focus-visible {
  outline: none;
  box-shadow: var(--focus-ring);
}
.icon-picker__item--selected {
  border-color: var(--primary);
  box-shadow: inset 0 0 0 1px var(--primary);
}
</style>
