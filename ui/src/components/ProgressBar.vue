<template>
  <div
    class="progress"
    role="progressbar"
    :aria-valuenow="Math.round(clamped)"
    aria-valuemin="0"
    aria-valuemax="100"
    :aria-label="label"
  >
    <div class="fill" :style="{ width: `${clamped}%` }" />
  </div>
</template>

<script lang="ts">
import { defineComponent } from 'vue'

export default defineComponent({
  name: 'ProgressBar',
  props: {
    /** 0–100. */
    percent: { type: Number, required: true },
    label: { type: String, default: 'Progress' },
  },
  computed: {
    clamped(): number {
      return Math.min(100, Math.max(0, this.percent))
    },
  },
})
</script>

<style scoped>
.progress {
  height: 6px;
  width: 100%;
  min-width: 120px;
  border-radius: 3px;
  background: var(--border);
  overflow: hidden;
}
.fill {
  height: 100%;
  background: var(--accent-arm);
  transition: width 0.2s ease;
}
</style>
