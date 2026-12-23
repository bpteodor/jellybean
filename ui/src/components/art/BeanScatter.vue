<template>
  <!-- A few beans scattered as a soft backdrop (decorative). -->
  <svg
    class="bean-scatter"
    viewBox="0 0 640 200"
    preserveAspectRatio="xMidYMid slice"
    aria-hidden="true"
    focusable="false"
  >
    <JellyBean
      v-for="(bean, index) in beans"
      :key="index"
      :x="bean.x"
      :y="bean.y"
      :rotate="bean.r"
      :scale="bean.s"
      :color="bean.c"
      :glossy="false"
    />
  </svg>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { CANDY } from './bean'
import JellyBean from './JellyBean.vue'

/** Fixed positions (no randomness: the backdrop looks the same every time). */
const LAYOUT: [number, number, number, number][] = [
  [48, 38, -24, 1.1],
  [132, 150, 18, 0.9],
  [214, 64, 52, 0.7],
  [96, 104, 140, 0.6],
  [430, 40, -10, 0.8],
  [520, 120, 34, 1.2],
  [600, 44, -48, 0.7],
  [452, 170, 120, 0.75],
  [574, 186, 8, 0.6],
  [20, 176, 70, 0.8],
]

export default defineComponent({
  name: 'BeanScatter',
  components: { JellyBean },
  props: {
    /** First candy colour to use, to vary the backdrop between VMs. */
    offset: { type: Number, default: 0 },
  },
  computed: {
    beans(): { x: number; y: number; r: number; s: number; c: string }[] {
      return LAYOUT.map(([x, y, r, s], i) => ({
        x,
        y,
        r,
        s,
        c: CANDY[(i + this.offset) % CANDY.length]!,
      }))
    },
  },
})
</script>

<style scoped>
.bean-scatter {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  opacity: var(--scatter-opacity);
  pointer-events: none;
}
</style>
