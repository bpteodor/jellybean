<template>
  <div v-if="draft" class="step">
    <h3 class="step__title">CPU and memory</h3>
    <p class="step__lead">
      The marks show what suits {{ osName }}. Your Mac keeps the rest; you can change this later.
    </p>
    <MSlider
      :model-value="draft.system.cores"
      label="CPU cores"
      :min="1"
      :max="hostCpus"
      :step="1"
      :marks="coreMarks"
      :format="coresText"
      :hint="`Your Mac has ${hostCpus} cores.`"
      data-test="hw-cores"
      @update:model-value="draft.system.cores = $event"
    />
    <MSlider
      :model-value="draft.system.memory_mib"
      label="Memory"
      :min="minMemory"
      :max="memoryMax"
      :step="memoryStep"
      :marks="memoryMarks"
      :format="memoryText"
      :hint="`Up to ${memoryText(memoryMax)} — 80 % of your Mac's memory.`"
      data-test="hw-memory"
      @update:model-value="draft.system.memory_mib = $event"
    />
  </div>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapState } from 'pinia'
import { MIN_MEMORY_MIB, useWizardStore } from '../../../stores/wizard'
import MSlider from '../../ui/MSlider.vue'

const MEMORY_STEP = 256

/** Memory in MiB as "512 MB", "1.5 GB", "8 GB". */
export function memoryText(mib: number): string {
  if (mib < 1024) return `${mib} MB`
  const gb = mib / 1024
  return `${Number.isInteger(gb) ? gb : gb.toFixed(gb < 10 ? 2 : 1).replace(/0$/, '')} GB`
}

/** Step 4: cores and memory, limited to what the Mac has. */
export default defineComponent({
  name: 'HardwareStep',
  components: { MSlider },
  data() {
    return { minMemory: MIN_MEMORY_MIB, memoryStep: MEMORY_STEP }
  },
  computed: {
    ...mapState(useWizardStore, ['draft', 'hostCpus', 'maxMemoryMib', 'recommended', 'os']),
    osName(): string {
      return this.os === 'windows' ? 'Windows' : this.os === 'linux' ? 'Linux' : 'this system'
    },
    /** The highest value the slider can reach in steps from the minimum. */
    memoryMax(): number {
      const steps = Math.floor((this.maxMemoryMib - MIN_MEMORY_MIB) / MEMORY_STEP)
      return MIN_MEMORY_MIB + Math.max(0, steps) * MEMORY_STEP
    },
    coreMarks(): { value: number; label: string }[] {
      const r = this.recommended?.cores
      return r && r <= this.hostCpus ? [{ value: r, label: 'recommended' }] : []
    },
    memoryMarks(): { value: number; label: string }[] {
      const r = this.recommended?.memoryMib
      return r && r <= this.memoryMax ? [{ value: r, label: 'recommended' }] : []
    },
  },
  methods: {
    memoryText,
    coresText(n: number): string {
      return n === 1 ? '1 core' : `${n} cores`
    },
  },
})
</script>

<style src="./step.css" scoped></style>
<style scoped>
.step :deep(.m-field) {
  max-width: 520px;
}
</style>
