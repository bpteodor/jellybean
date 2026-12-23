<template>
  <MCard title="Activity" class="live-stats" data-test="live-stats">
    <template #actions>
      <span class="live-stats__note">Last 2 minutes</span>
    </template>
    <div class="live-stats__grid">
      <div class="live-stats__item" data-test="live-cpu">
        <div class="live-stats__head">
          <span class="live-stats__label">CPU</span>
          <span class="live-stats__value">{{ cpuText }}</span>
        </div>
        <MSparkline
          :values="cpuValues"
          :max="100"
          :capacity="capacity"
          :width="240"
          label="CPU use over the last two minutes"
        />
        <span class="live-stats__sub">of {{ cores }} {{ cores === 1 ? 'core' : 'cores' }}</span>
      </div>
      <div class="live-stats__item" data-test="live-ram">
        <div class="live-stats__head">
          <span class="live-stats__label">Memory</span>
          <span class="live-stats__value">{{ ramText }}</span>
        </div>
        <MSparkline
          :values="history.rss"
          :max="ramMax"
          :capacity="capacity"
          :width="240"
          label="Memory use over the last two minutes"
        />
        <span class="live-stats__sub">of {{ formatMib(memoryMib) }} given to the VM</span>
      </div>
    </div>
  </MCard>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapState } from 'pinia'
import { formatBytes, formatMib } from '../../format'
import { HISTORY, cpuShare, useStatsStore, type StatsHistory } from '../../stores/stats'
import MCard from '../ui/MCard.vue'
import MSparkline from '../ui/MSparkline.vue'

const MIB = 1024 * 1024

/** CPU and memory sparklines of a running VM's QEMU process. */
export default defineComponent({
  name: 'VmLiveStats',
  components: { MCard, MSparkline },
  props: {
    vmId: { type: String, required: true },
    cores: { type: Number, required: true },
    memoryMib: { type: Number, required: true },
  },
  data() {
    return { capacity: HISTORY }
  },
  computed: {
    ...mapState(useStatsStore, ['historyOf']),
    history(): StatsHistory {
      return this.historyOf(this.vmId)
    },
    cpuValues(): number[] {
      return this.history.cpu.map((c) => cpuShare(c, this.cores))
    },
    cpuText(): string {
      const v = this.cpuValues
      return v.length ? `${Math.round(v[v.length - 1])} %` : '—'
    },
    ramText(): string {
      const r = this.history.rss
      return r.length ? formatBytes(r[r.length - 1]) : '—'
    },
    /** The VM's RAM, or more when QEMU's own overhead goes past it. */
    ramMax(): number {
      return Math.max(this.memoryMib * MIB, ...this.history.rss)
    },
  },
  methods: { formatMib },
})
</script>

<style scoped>
.live-stats__note,
.live-stats__sub {
  color: var(--text-muted);
  font-size: var(--text-xs);
}
.live-stats__grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
  gap: var(--space-4);
}
.live-stats__item {
  display: flex;
  min-width: 0;
  flex-direction: column;
  gap: var(--space-1);
}
.live-stats__item :deep(.m-sparkline) {
  width: 100%;
}
.live-stats__head {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
}
.live-stats__label {
  color: var(--text-muted);
  font-size: var(--text-sm);
}
.live-stats__value {
  font-variant-numeric: tabular-nums;
  font-weight: 600;
}
</style>
