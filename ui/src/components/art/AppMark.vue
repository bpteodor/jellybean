<template>
  <svg
    class="app-mark"
    :class="{ 'app-mark--line': line }"
    viewBox="0 0 24 24"
    :width="size"
    :height="size"
    role="img"
    aria-label="Jellybean"
  >
    <!-- Same artwork as assets/app-icon.svg: a line-art jellybean holding the >_ chevron. -->
    <rect v-if="!line" width="24" height="24" rx="5.5" class="app-mark__tile" />
    <g
      fill="none"
      stroke="currentColor"
      stroke-linecap="round"
      stroke-linejoin="round"
      data-test="mark-bean"
    >
      <path :d="bean" transform="translate(2.6 6.3) scale(0.47)" stroke-width="3.4" />
      <path d="M7.9 10.5l2.5 2-2.5 2" stroke-width="1.6" />
      <path d="M12 14.6h3.4" stroke-width="1.6" />
    </g>
  </svg>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { BEAN_PATH } from './bean'

/**
 * The Jellybean mark in the design system's style: a signal-red logo tile with a white line-art
 * jellybean around the terminal chevron `>_`. `line` draws only the strokes in the current colour.
 */
export default defineComponent({
  name: 'AppMark',
  props: {
    size: { type: Number, default: 24 },
    line: { type: Boolean, default: false },
  },
  data() {
    return { bean: BEAN_PATH }
  },
})
</script>

<style scoped>
.app-mark {
  display: inline-block;
  flex: none;
  color: var(--on-primary);
}
.app-mark--line {
  color: inherit;
}
.app-mark__tile {
  fill: var(--primary);
}
</style>
