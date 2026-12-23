<template>
  <div v-if="draft" class="tab">
    <MSlider
      v-model="draft.system.cores"
      label="CPU cores"
      :min="1"
      :max="maxCores"
      :format="coresText"
      :hint="`This Mac has ${hostCpus} cores.`"
      :disabled="locked"
      data-test="set-cores"
    />
    <MSlider
      v-model="draft.system.memory_mib"
      label="Memory"
      :min="minMemory"
      :max="maxMemory"
      :step="memoryStep"
      :format="memoryText"
      :hint="`Up to ${memoryText(maxMemory)} — 80 % of this Mac.`"
      :disabled="locked"
      data-test="set-memory"
    />
    <p v-if="overLimit" class="system__warning" role="alert" data-test="system-over">
      {{ overLimit }}
    </p>
    <div class="tab__grid">
      <MSelect
        v-model="draft.system.accel_pref"
        label="Acceleration"
        :options="accelOptions"
        :disabled="locked"
        hint="Automatic uses the hypervisor when it can, else emulation (TCG)."
        data-test="set-accel"
      />
      <MSelect
        v-model="draft.system.machine"
        label="Machine type"
        :options="machines"
        :disabled="locked"
        hint="QEMU -machine."
        data-test="set-machine"
      />
      <MSelect
        v-model="draft.system.cpu_model"
        label="CPU model"
        :options="cpus"
        :disabled="locked"
        :hint="cpuHint"
        data-test="set-cpu"
      />
    </div>
  </div>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapState } from 'pinia'
import { useSettingsStore } from '../../../stores/settings'
import { useVmsStore } from '../../../stores/vms'
import { MIN_MEMORY_MIB } from '../../../stores/wizard'
import MSelect from '../../ui/MSelect.vue'
import MSlider from '../../ui/MSlider.vue'
import { memoryText } from '../../wizard/steps/HardwareStep.vue'
import { ACCEL_OPTIONS, cpuOptions, machineOptions, type Option } from '../options'

const MEMORY_STEP = 256

/** Cores, memory, acceleration, machine type and CPU model. */
export default defineComponent({
  name: 'SystemTab',
  components: { MSelect, MSlider },
  data() {
    return { accelOptions: ACCEL_OPTIONS, memoryStep: MEMORY_STEP }
  },
  computed: {
    ...mapState(useSettingsStore, ['draft', 'locked']),
    ...mapState(useVmsStore, ['hostInfo']),
    hostCpus(): number {
      return this.hostInfo?.resources.cpu_count ?? 4
    },
    hostMemory(): number {
      return this.hostInfo?.resources.memory_mib ?? 8192
    },
    /** The slider goes to the host's limit, or the saved value if that is higher. */
    maxCores(): number {
      return Math.max(this.hostCpus, this.draft?.system.cores ?? 1)
    },
    minMemory(): number {
      return Math.min(MIN_MEMORY_MIB, this.draft?.system.memory_mib ?? MIN_MEMORY_MIB)
    },
    maxMemory(): number {
      const limit = Math.floor(this.hostMemory * 0.8)
      const steps = Math.floor((limit - MIN_MEMORY_MIB) / MEMORY_STEP)
      return MIN_MEMORY_MIB + Math.max(0, steps) * MEMORY_STEP
    },
    /** The VM asks for more than this Mac allows (e.g. it was made on a bigger Mac). */
    overLimit(): string {
      const s = this.draft?.system
      if (!s) return ''
      if (s.cores > this.hostCpus)
        return `This Mac has ${this.hostCpus} cores: lower the cores to start the VM here.`
      if (s.memory_mib > Math.floor(this.hostMemory * 0.8))
        return `More memory than this Mac allows (80 %): lower it to start the VM here.`
      return ''
    },
    machines(): Option[] {
      return this.draft ? machineOptions(this.draft.arch, this.draft.system.machine) : []
    },
    cpus(): Option[] {
      return this.draft ? cpuOptions(this.draft.arch, this.draft.system.cpu_model) : []
    },
    cpuHint(): string {
      const model = this.draft?.system.cpu_model
      const x86 = this.draft?.arch === 'x86_64'
      if (model === 'host' || (model === 'max' && !x86))
        return x86
          ? "This Mac's CPU with the hypervisor; emulated, a lean x86-64-v2 CPU (the fastest)."
          : "This Mac's CPU with the hypervisor, every emulated feature otherwise."
      if (model === 'max')
        return "This Mac's CPU with the hypervisor; emulated, every feature (slower, most compatible)."
      return 'QEMU -cpu. A named model may need emulation.'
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

<style src="./tab.css" scoped></style>
<style scoped>
.system__warning {
  margin: 0;
  padding: var(--space-2) var(--space-3);
  border-radius: var(--radius-sm);
  background: var(--warning-soft);
  font-size: var(--text-sm);
}
</style>
