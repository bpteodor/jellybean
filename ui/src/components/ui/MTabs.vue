<template>
  <div class="m-tabs">
    <div class="m-tabs__list" role="tablist" :aria-label="ariaLabel" @keydown="onKeydown">
      <button
        v-for="tab in tabs"
        :id="tabId(tab.id)"
        :key="tab.id"
        type="button"
        role="tab"
        class="m-tabs__tab"
        :class="{ 'm-tabs__tab--active': tab.id === modelValue }"
        :aria-selected="tab.id === modelValue"
        :aria-controls="panelId(tab.id)"
        :tabindex="tab.id === modelValue ? 0 : -1"
        :disabled="tab.disabled"
        @click="select(tab.id)"
      >
        {{ tab.label }}
      </button>
    </div>
    <div
      :id="panelId(modelValue)"
      class="m-tabs__panel"
      role="tabpanel"
      :aria-labelledby="tabId(modelValue)"
    >
      <slot :name="modelValue">
        <slot :active="modelValue" />
      </slot>
    </div>
  </div>
</template>

<script lang="ts">
import { defineComponent, type PropType } from 'vue'
import { uid } from './uid'

export interface TabItem {
  id: string
  label: string
  disabled?: boolean
}

/** Tab strip for `v-model` (the active tab id). Content goes in a slot named after the tab id. */
export default defineComponent({
  name: 'MTabs',
  props: {
    modelValue: { type: String, required: true },
    tabs: { type: Array as PropType<TabItem[]>, required: true },
    ariaLabel: { type: String, default: undefined },
  },
  emits: {
    'update:modelValue': (value: string) => typeof value === 'string',
  },
  data() {
    return { base: uid('tabs') }
  },
  methods: {
    tabId(id: string) {
      return `${this.base}-tab-${id}`
    },
    panelId(id: string) {
      return `${this.base}-panel-${id}`
    },
    select(id: string) {
      if (id !== this.modelValue) this.$emit('update:modelValue', id)
    },
    onKeydown(event: KeyboardEvent) {
      const enabled = this.tabs.filter((t) => !t.disabled)
      const index = enabled.findIndex((t) => t.id === this.modelValue)
      let next: number
      if (event.key === 'ArrowRight') next = (index + 1) % enabled.length
      else if (event.key === 'ArrowLeft') next = (index - 1 + enabled.length) % enabled.length
      else if (event.key === 'Home') next = 0
      else if (event.key === 'End') next = enabled.length - 1
      else return
      event.preventDefault()
      const tab = enabled[next]
      if (!tab) return
      this.select(tab.id)
      void this.$nextTick(() => document.getElementById(this.tabId(tab.id))?.focus())
    },
  },
})
</script>

<style scoped>
.m-tabs {
  display: flex;
  flex-direction: column;
  min-height: 0;
}
.m-tabs__list {
  display: flex;
  gap: var(--space-1);
  border-bottom: 1px solid var(--border);
}
.m-tabs__tab {
  position: relative;
  padding: var(--space-2) var(--space-3);
  border: none;
  background: transparent;
  color: var(--text-muted);
  font: inherit;
  font-size: var(--text-base);
  font-weight: var(--weight-medium);
  cursor: pointer;
  border-radius: var(--radius-sm) var(--radius-sm) 0 0;
}
.m-tabs__tab:hover:not(:disabled) {
  color: var(--text);
}
.m-tabs__tab:focus-visible {
  outline: none;
  box-shadow: var(--focus-ring);
}
.m-tabs__tab:disabled {
  opacity: 0.45;
  cursor: default;
}
.m-tabs__tab--active {
  color: var(--text);
}
.m-tabs__tab--active::after {
  content: '';
  position: absolute;
  left: var(--space-2);
  right: var(--space-2);
  bottom: -1px;
  height: 2px;
  border-radius: 2px;
  background: var(--accent);
}
.m-tabs__panel {
  padding-top: var(--space-4);
  min-height: 0;
}
</style>
