<template>
  <div class="choice-wrap" :class="{ 'choice-wrap--extra': !!$slots.extra }">
    <button
      v-bind="$attrs"
      type="button"
      role="radio"
      class="choice"
      :class="{ 'choice--selected': selected }"
      :aria-checked="selected ? 'true' : 'false'"
      :disabled="disabled"
      @click="$emit('select')"
    >
      <span v-if="$slots.icon" class="choice__icon"><slot name="icon" /></span>
      <span class="choice__text">
        <span class="choice__title">
          {{ title }}
          <MBadge v-if="tag" :tone="tagTone">{{ tag }}</MBadge>
        </span>
        <span v-if="description" class="choice__desc">{{ description }}</span>
        <slot />
      </span>
    </button>
    <!-- Controls (e.g. Choose ISO…) sit on the card but outside its button: a button may not
         contain another. -->
    <div
      v-if="$slots.extra"
      class="choice__extra"
      :class="{ 'choice__extra--icon': !!$slots.icon }"
    >
      <slot name="extra" />
    </div>
  </div>
</template>

<script lang="ts">
import { defineComponent, type PropType } from 'vue'
import MBadge, { type BadgeTone } from '../ui/MBadge.vue'

/** A large selectable card (one option of a radio group). */
export default defineComponent({
  name: 'WizardChoice',
  components: { MBadge },
  inheritAttrs: false,
  props: {
    title: { type: String, required: true },
    description: { type: String, default: '' },
    selected: { type: Boolean, default: false },
    tag: { type: String, default: '' },
    tagTone: { type: String as PropType<BadgeTone>, default: 'neutral' },
    disabled: { type: Boolean, default: false },
  },
  emits: ['select'],
})
</script>

<style scoped>
.choice-wrap {
  display: grid;
}
.choice-wrap > * {
  grid-area: 1 / 1;
}
.choice-wrap--extra .choice {
  padding-bottom: calc(var(--space-4) + 40px);
}
.choice__extra {
  align-self: end;
  padding: 0 var(--space-5) var(--space-4);
  pointer-events: none;
}
.choice__extra--icon {
  padding-left: calc(var(--space-5) + 28px + var(--space-4));
}
.choice__extra > :deep(*) {
  pointer-events: auto;
}
.choice {
  display: flex;
  align-items: flex-start;
  gap: var(--space-4);
  width: 100%;
  padding: var(--space-4) var(--space-5);
  border: 1px solid var(--border-strong);
  border-radius: var(--radius-md);
  background: var(--surface-raised);
  color: var(--text);
  font: inherit;
  text-align: left;
  cursor: pointer;
  transition: border-color var(--duration-fast) var(--ease);
}
.choice:not(:disabled):hover {
  border-color: var(--ink-subtle);
}
.choice:focus-visible {
  outline: none;
  box-shadow: var(--focus-ring);
}
.choice--selected,
.choice--selected:not(:disabled):hover {
  border-color: var(--primary);
  box-shadow: inset 0 0 0 1px var(--primary);
}
.choice:disabled {
  opacity: 0.45;
  cursor: default;
}
.choice__icon {
  display: flex;
  flex: none;
  color: var(--text-muted);
}
.choice__icon :deep(svg:not(.os-icon svg)) {
  width: 28px;
  height: 28px;
  stroke-width: 1.75;
}
.choice__text {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
  min-width: 0;
}
.choice__title {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  font-family: var(--font-display);
  font-size: var(--text-lg);
  font-weight: var(--weight-semibold);
  letter-spacing: var(--tracking-display);
}
.choice__desc {
  color: var(--text-muted);
  font-size: var(--text-base);
}
</style>
