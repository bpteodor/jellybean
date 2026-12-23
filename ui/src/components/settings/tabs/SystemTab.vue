<template>
  <div v-if="draft" class="tab">
    <div class="tab__grid">
      <MNumberInput
        v-model="draft.system.cores"
        label="CPU cores"
        :min="1"
        :max="hostCpus ?? undefined"
        :hint="hostCpus ? `This Mac has ${hostCpus}.` : ''"
        :disabled="locked"
        data-test="set-cores"
      />
      <MNumberInput
        v-model="draft.system.memory_mib"
        label="Memory"
        unit="MB"
        :min="64"
        :step="256"
        :hint="memoryHint"
        :disabled="locked"
        data-test="set-memory"
      />
      <MSelect
        v-model="draft.system.firmware"
        label="Firmware"
        :options="firmware"
        :disabled="locked"
        data-test="set-firmware"
      />
      <MSelect
        v-model="draft.system.accel_pref"
        label="Acceleration"
        :options="accelOptions"
        :disabled="locked"
        hint="Automatic uses the hypervisor when it can, else emulation (TCG)."
        data-test="set-accel"
      />
      <MTextInput
        v-model="draft.system.machine"
        label="Machine type"
        :disabled="locked"
        hint="QEMU -machine, e.g. virt or q35."
        data-test="set-machine"
      />
      <MTextInput
        v-model="draft.system.cpu_model"
        label="CPU model"
        :disabled="locked"
        hint="QEMU -cpu, e.g. host or max."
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
import MNumberInput from '../../ui/MNumberInput.vue'
import MSelect from '../../ui/MSelect.vue'
import MTextInput from '../../ui/MTextInput.vue'
import { ACCEL_OPTIONS, firmwareOptions, type Option } from '../options'

/** Cores, memory, firmware, acceleration, machine and CPU model. */
export default defineComponent({
  name: 'SystemTab',
  components: { MNumberInput, MSelect, MTextInput },
  data() {
    return { accelOptions: ACCEL_OPTIONS }
  },
  computed: {
    ...mapState(useSettingsStore, ['draft', 'locked']),
    ...mapState(useVmsStore, ['hostInfo']),
    hostCpus(): number | null {
      return this.hostInfo?.resources.cpu_count ?? null
    },
    memoryHint(): string {
      const total = this.hostInfo?.resources.memory_mib
      return total ? `Up to ${Math.floor((total * 0.8) / 1024)} GB (80 % of this Mac).` : ''
    },
    firmware(): Option[] {
      return this.draft ? firmwareOptions(this.draft.arch) : []
    },
  },
})
</script>

<style src="./tab.css" scoped></style>
