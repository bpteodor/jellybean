<template>
  <span
    class="m-tooltip"
    @mouseenter="show"
    @mouseleave="hide"
    @focusin="show"
    @focusout="hide"
    @keydown.esc="hide"
  >
    <span :aria-describedby="open ? id : undefined" class="m-tooltip__anchor"><slot /></span>
    <span
      v-if="open"
      :id="id"
      role="tooltip"
      class="m-tooltip__bubble"
      :class="[
        `m-tooltip__bubble--${placement}`,
        `m-tooltip__bubble--${align}`,
        { 'm-tooltip__bubble--wide': wide },
      ]"
    >
      <slot name="content">{{ text }}</slot>
    </span>
  </span>
</template>

<script lang="ts">
import { defineComponent, type PropType } from 'vue'
import { uid } from './uid'

/** Shows `text` (or the `content` slot) above or below its child on hover and keyboard focus. */
export default defineComponent({
  name: 'MTooltip',
  props: {
    text: { type: String, default: '' },
    placement: { type: String as PropType<'top' | 'bottom'>, default: 'top' },
    delay: { type: Number, default: 350 },
    disabled: { type: Boolean, default: false },
    /** `start` lines the bubble up with the child's left edge (for long help near a left edge). */
    align: { type: String as PropType<'center' | 'start'>, default: 'center' },
    /** Room for a few paragraphs of help instead of a short hint. */
    wide: { type: Boolean, default: false },
  },
  data() {
    return {
      id: uid('tooltip'),
      open: false,
      timer: undefined as ReturnType<typeof setTimeout> | undefined,
    }
  },
  beforeUnmount() {
    clearTimeout(this.timer)
  },
  methods: {
    show() {
      if (this.disabled) return
      clearTimeout(this.timer)
      this.timer = setTimeout(() => (this.open = true), this.delay)
    },
    hide() {
      clearTimeout(this.timer)
      this.open = false
    },
  },
})
</script>

<style scoped>
.m-tooltip {
  position: relative;
  display: inline-flex;
}
.m-tooltip__anchor {
  display: inline-flex;
}
.m-tooltip__bubble {
  position: absolute;
  left: 50%;
  z-index: var(--z-tooltip);
  transform: translateX(-50%);
  width: max-content;
  max-width: 280px;
  padding: var(--space-2) var(--space-3);
  border-radius: var(--radius-md);
  background: var(--n-900);
  color: var(--n-0);
  font-size: var(--text-sm);
  font-weight: var(--weight-regular);
  line-height: var(--leading-normal);
  text-align: left;
  white-space: normal;
  box-shadow: var(--shadow-lg);
  pointer-events: none;
}
.m-tooltip__bubble--start {
  left: 0;
  transform: none;
}
.m-tooltip__bubble--wide {
  max-width: 420px;
}
.m-tooltip__bubble--top {
  bottom: calc(100% + 6px);
}
.m-tooltip__bubble--bottom {
  top: calc(100% + 6px);
}
</style>
