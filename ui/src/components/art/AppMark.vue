<template>
  <svg
    class="app-mark"
    viewBox="0 0 1024 1024"
    :width="size"
    :height="size"
    role="img"
    aria-label="Jellybean"
  >
    <!-- Three nested doll outlines (same artwork as assets/app-icon.svg). -->
    <rect v-if="tile" x="64" y="64" width="896" height="896" rx="200" fill="#1f2430" />
    <g fill="none" stroke-linecap="round">
      <path :d="outer" stroke="var(--accent-arm)" stroke-width="40" />
      <path :d="middle" stroke="var(--accent-x86)" stroke-width="32" />
      <path :d="inner" :stroke="tile ? '#f2f2f2' : 'currentColor'" stroke-width="24" />
    </g>
  </svg>
</template>

<script lang="ts">
import { defineComponent } from 'vue'

/** The Jellybean mark: three nested dolls. `tile` draws it on the dark app-icon square. */
export default defineComponent({
  name: 'AppMark',
  props: {
    size: { type: Number, default: 24 },
    tile: { type: Boolean, default: false },
  },
  data() {
    return {
      outer:
        'M512 150c-95 0-160 70-160 160 0 40 12 72 30 98-70 48-118 130-118 230 0 150 110 236 248 236s248-86 248-236c0-100-48-182-118-230 18-26 30-58 30-98 0-90-65-160-160-160z',
      middle:
        'M512 330c-60 0-100 44-100 100 0 25 8 45 18 62-44 30-74 82-74 145 0 94 70 150 156 150s156-56 156-150c0-63-30-115-74-145 10-17 18-37 18-62 0-56-40-100-100-100z',
      inner:
        'M512 520c-32 0-54 24-54 54 0 13 4 24 10 33-24 16-40 44-40 78 0 50 38 82 84 82s84-32 84-82c0-34-16-62-40-78 6-9 10-20 10-33 0-30-22-54-54-54z',
    }
  },
})
</script>

<style scoped>
.app-mark {
  display: inline-block;
  flex: none;
  color: var(--text);
}
</style>
