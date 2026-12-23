<template>
  <svg
    class="app-mark"
    viewBox="0 0 48 48"
    :width="size"
    :height="size"
    role="img"
    aria-label="Jellybean"
  >
    <!-- Three jellybeans (same artwork as assets/app-icon.svg). -->
    <rect v-if="tile" x="2" y="2" width="44" height="44" rx="10" fill="#fff4f0" />
    <JellyBean :x="16" :y="17" :rotate="32" :scale="0.44" color="var(--candy-tangerine)" />
    <JellyBean :x="32.5" :y="16" :rotate="-34" :scale="0.42" color="var(--candy-blueberry)" />
    <JellyBean
      data-test="mark-front"
      :x="24.5"
      :y="29"
      :rotate="-8"
      :scale="0.7"
      color="var(--candy-berry)"
    />
  </svg>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import JellyBean from './JellyBean.vue'

/**
 * The Jellybean mark: tangerine (ARM), blueberry (x86) and raspberry beans.
 * `tile` draws it on the app icon's light square.
 */
export default defineComponent({
  name: 'AppMark',
  components: { JellyBean },
  props: {
    size: { type: Number, default: 24 },
    tile: { type: Boolean, default: false },
  },
})
</script>

<style scoped>
.app-mark {
  display: inline-block;
  flex: none;
}
</style>
