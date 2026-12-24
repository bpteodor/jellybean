<template>
  <svg
    class="bean-icon"
    viewBox="-1 -1 42 28"
    :width="size"
    :height="Math.round((size * 28) / 42)"
    aria-hidden="true"
  >
    <path :d="bean" fill="currentColor" />
    <!-- A soft shine, so it reads as a glossy jellybean and not a blob. -->
    <path d="M11 7.5c3.5-2.4 7.4-1.4 10.5-1.8" class="bean-icon__shine" />
  </svg>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { BEAN_PATH } from './bean'

/** One solid jellybean in the current colour (`size` is the width in px). */
export default defineComponent({
  name: 'BeanIcon',
  props: {
    size: { type: Number, default: 20 },
  },
  data() {
    return { bean: BEAN_PATH }
  },
})
</script>

<style scoped>
.bean-icon {
  display: inline-block;
  flex: none;
}
.bean-icon__shine {
  fill: none;
  stroke: rgb(255 255 255 / 55%);
  stroke-width: 2.6;
  stroke-linecap: round;
}
</style>
