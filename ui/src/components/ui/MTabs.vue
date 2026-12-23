<template>
  <div class="m-tabs" :class="`m-tabs--${orientation}`">
    <div
      class="m-tabs__list"
      role="tablist"
      :aria-label="ariaLabel"
      :aria-orientation="orientation"
      @keydown="onKeydown"
    >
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
        <span v-if="tab.marked" class="m-tabs__mark" data-test="tab-mark">
          <span class="m-tabs__mark-text">{{ tab.markLabel ?? '(marked)' }}</span>
        </span>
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
  /** Shows a dot after the label, e.g. for unsaved changes; `markLabel` is read out. */
  marked?: boolean
  markLabel?: string
}

/** Tab strip for `v-model` (the active tab id). Content goes in a slot named after the tab id. */
export default defineComponent({
  name: 'MTabs',
  props: {
    modelValue: { type: String, required: true },
    tabs: { type: Array as PropType<TabItem[]>, required: true },
    ariaLabel: { type: String, default: undefined },
    /** Vertical: the tab list is a column on the left (arrow keys up / down). */
    orientation: { type: String as PropType<'horizontal' | 'vertical'>, default: 'horizontal' },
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
      const vertical = this.orientation === 'vertical'
      const forward = vertical ? 'ArrowDown' : 'ArrowRight'
      const backward = vertical ? 'ArrowUp' : 'ArrowLeft'
      if (event.key === forward) next = (index + 1) % enabled.length
      else if (event.key === backward) next = (index - 1 + enabled.length) % enabled.length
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
.m-tabs__mark {
  display: inline-block;
  width: 6px;
  height: 6px;
  margin-left: 6px;
  border-radius: 50%;
  background: var(--primary);
  vertical-align: middle;
}
.m-tabs__mark-text {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip: rect(0 0 0 0);
}
.m-tabs__panel {
  padding-top: var(--space-4);
  min-height: 0;
}

/* Vertical: a list column beside the panel. */
.m-tabs--vertical {
  flex-direction: row;
}
.m-tabs--vertical .m-tabs__list {
  flex-direction: column;
  flex: none;
  gap: 2px;
  width: 168px;
  overflow-y: auto;
  padding: var(--space-4) var(--space-3);
  border-bottom: none;
  border-right: 1px solid var(--border);
}
.m-tabs--vertical .m-tabs__tab {
  padding: 7px var(--space-3);
  border-radius: var(--radius-sm);
  text-align: left;
}
.m-tabs--vertical .m-tabs__tab:hover:not(:disabled) {
  background: var(--surface-hover);
}
.m-tabs--vertical .m-tabs__tab--active {
  background: var(--surface-hover);
  font-weight: var(--weight-semibold);
}
.m-tabs--vertical .m-tabs__tab--active::after {
  left: 0;
  right: auto;
  top: 7px;
  bottom: 7px;
  width: 2px;
  height: auto;
  background: var(--primary);
}
.m-tabs--vertical .m-tabs__panel {
  flex: 1;
  min-width: 0;
  padding: var(--space-5) var(--space-6);
  overflow-y: auto;
}
</style>
