<template>
  <svg
    class="m-sparkline"
    :viewBox="`0 0 ${width} ${height}`"
    :width="width"
    :height="height"
    preserveAspectRatio="none"
    role="img"
    :aria-label="label"
  >
    <path v-if="points.length > 1" class="m-sparkline__area" :d="areaPath" />
    <polyline v-if="points.length > 1" class="m-sparkline__line" :points="linePoints" />
    <circle
      v-if="points.length"
      class="m-sparkline__dot"
      :cx="last[0]"
      :cy="last[1]"
      r="2"
      data-test="sparkline-dot"
    />
  </svg>
</template>

<script lang="ts">
import { defineComponent, type PropType } from 'vue'

/**
 * A small SVG line chart of recent values, newest on the right. The y axis runs from 0 to `max`
 * (or the largest value, when `max` is 0); `capacity` points fill the width, so a short history
 * starts at the right edge and grows to the left.
 */
export default defineComponent({
  name: 'MSparkline',
  props: {
    values: { type: Array as PropType<number[]>, required: true },
    max: { type: Number, default: 0 },
    capacity: { type: Number, default: 60 },
    width: { type: Number, default: 160 },
    height: { type: Number, default: 36 },
    /** What the chart shows, for screen readers. */
    label: { type: String, required: true },
  },
  computed: {
    top(): number {
      const peak = Math.max(0, ...this.values)
      return this.max > 0 ? Math.max(this.max, 1e-9) : peak > 0 ? peak : 1
    },
    points(): [number, number][] {
      const n = Math.max(2, this.capacity)
      const step = this.width / (n - 1)
      const vals = this.values.slice(-n)
      const start = n - vals.length
      const pad = 2
      const h = this.height - pad * 2
      return vals.map((v, i) => {
        const y = pad + h - (Math.min(Math.max(v, 0), this.top) / this.top) * h
        return [round((start + i) * step), round(y)]
      })
    },
    last(): [number, number] {
      return this.points[this.points.length - 1]
    },
    linePoints(): string {
      return this.points.map(([x, y]) => `${x},${y}`).join(' ')
    },
    areaPath(): string {
      const p = this.points
      const first = p[0]
      return `M${first[0]},${this.height} ${p.map(([x, y]) => `L${x},${y}`).join(' ')} L${this.last[0]},${this.height} Z`
    },
  },
})

function round(n: number): number {
  return Math.round(n * 10) / 10
}
</script>

<style scoped>
.m-sparkline {
  display: block;
  overflow: visible;
}
.m-sparkline__line {
  fill: none;
  stroke: var(--accent);
  stroke-linejoin: round;
  stroke-width: 1.5;
  vector-effect: non-scaling-stroke;
}
.m-sparkline__area {
  fill: var(--accent);
  opacity: 0.12;
}
.m-sparkline__dot {
  fill: var(--accent);
}
</style>
