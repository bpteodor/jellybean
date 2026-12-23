<template>
  <!-- One bean as an SVG group: place it inside an <svg> and position it with x/y/rotate/scale. -->
  <g :transform="transform">
    <path :d="path" :fill="color" stroke="#000" stroke-opacity="0.08" stroke-width="0.8" />
    <ellipse
      :cx="shine.cx"
      :cy="shine.cy"
      :rx="shine.rx"
      :ry="shine.ry"
      :transform="`rotate(${shine.rotate} ${shine.cx} ${shine.cy})`"
      fill="#fff"
      :opacity="glossy ? 0.6 : 0.35"
    />
    <circle v-if="glossy" cx="21.5" cy="5.6" r="1.1" fill="#fff" opacity="0.5" />
  </g>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { BEAN_HEIGHT, BEAN_PATH, BEAN_SHINE, BEAN_WIDTH } from './bean'

/** A single jellybean (SVG group), centred on x/y. */
export default defineComponent({
  name: 'JellyBean',
  props: {
    x: { type: Number, default: 0 },
    y: { type: Number, default: 0 },
    /** Degrees. */
    rotate: { type: Number, default: 0 },
    /** 1 = 40 units wide. */
    scale: { type: Number, default: 1 },
    color: { type: String, default: 'var(--candy-berry)' },
    glossy: { type: Boolean, default: true },
  },
  data() {
    return { path: BEAN_PATH, shine: BEAN_SHINE }
  },
  computed: {
    transform(): string {
      const cx = BEAN_WIDTH / 2
      const cy = BEAN_HEIGHT / 2
      return `translate(${this.x} ${this.y}) rotate(${this.rotate}) scale(${this.scale}) translate(${-cx} ${-cy})`
    },
  },
})
</script>
