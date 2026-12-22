<template>
  <div v-if="running.length" class="ops" aria-live="polite" data-test="ops">
    <div v-for="op in running" :key="op.id" class="ops__item">
      <span class="ops__label">{{ op.label }}</span>
      <ProgressBar :percent="op.percent" :label="op.label" />
      <span class="ops__pct">{{ Math.floor(op.percent) }} %</span>
    </div>
  </div>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapState } from 'pinia'
import { useOpsStore } from '../../stores/ops'
import ProgressBar from '../ProgressBar.vue'

/** Long operations in progress (disk imports), shown at the bottom of the sidebar. */
export default defineComponent({
  name: 'OpsIndicator',
  components: { ProgressBar },
  computed: {
    ...mapState(useOpsStore, ['running']),
  },
})
</script>

<style scoped>
.ops {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  padding: var(--space-2) var(--space-4);
  border-top: 1px solid var(--border);
}
.ops__item {
  display: grid;
  grid-template-columns: 1fr auto;
  gap: 2px var(--space-2);
  font-size: var(--text-xs);
}
.ops__label {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--text-muted);
}
.ops__pct {
  grid-row: 1;
  grid-column: 2;
  color: var(--text-faint);
  font-variant-numeric: tabular-nums;
}
.ops__item :deep(.progress) {
  grid-column: 1 / -1;
}
</style>
