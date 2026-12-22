<template>
  <svg
    class="dolls"
    viewBox="0 0 240 150"
    :width="width"
    :height="(width * 150) / 240"
    aria-hidden="true"
  >
    <!-- Original empty-state art: three nesting dolls in a row, largest to smallest. -->
    <ellipse cx="120" cy="139" rx="100" ry="6" fill="var(--surface-sunken)" />
    <g
      v-for="doll in dolls"
      :key="doll.key"
      :transform="`translate(${doll.x} ${doll.y}) scale(${doll.scale})`"
    >
      <path
        :d="silhouette"
        :fill="doll.fill"
        :stroke="doll.stroke"
        :stroke-width="doll.strokeWidth"
        stroke-linejoin="round"
      />
      <circle cx="512" cy="300" r="92" fill="var(--surface)" />
      <circle cx="482" cy="292" r="10" fill="var(--text-faint)" />
      <circle cx="542" cy="292" r="10" fill="var(--text-faint)" />
      <path
        d="M330 640h364"
        :stroke="doll.stroke"
        :stroke-width="doll.strokeWidth"
        stroke-linecap="round"
      />
    </g>
  </svg>
</template>

<script lang="ts">
import { defineComponent } from 'vue'

// Doll outline from the app mark (1024-unit grid: x 264–760, y 150–866).
const SILHOUETTE =
  'M512 150c-95 0-160 70-160 160 0 40 12 72 30 98-70 48-118 130-118 230 0 150 110 236 248 236s248-86 248-236c0-100-48-182-118-230 18-26 30-58 30-98 0-90-65-160-160-160z'
const BASELINE = 138
const TOP = 150
const BOTTOM = 866

function place(key: string, centerX: number, scale: number, fill: string, stroke: string) {
  return {
    key,
    scale,
    x: centerX - 512 * scale,
    y: BASELINE - BOTTOM * scale,
    fill,
    stroke,
    strokeWidth: 3 / scale,
    height: (BOTTOM - TOP) * scale,
  }
}

/** Nesting-doll illustration for empty states. */
export default defineComponent({
  name: 'DollsIllustration',
  props: {
    width: { type: Number, default: 220 },
  },
  data() {
    return {
      silhouette: SILHOUETTE,
      dolls: [
        place('large', 70, 0.16, 'var(--accent-arm-soft)', 'var(--accent-arm)'),
        place('medium', 150, 0.118, 'var(--accent-x86-soft)', 'var(--accent-x86)'),
        place('small', 205, 0.08, 'var(--surface-sunken)', 'var(--text-faint)'),
      ],
    }
  },
})
</script>

<style scoped>
.dolls {
  display: block;
}
</style>
