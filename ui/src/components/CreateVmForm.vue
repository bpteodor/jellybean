<template>
  <!-- novalidate: the backend validates (with clear messages); the browser's step check would
       reject values like 2048 for min=64 step=256. -->
  <form class="create" data-test="create-form" novalidate @submit.prevent="submit">
    <p class="create__intro">
      A quick form until the setup assistant arrives. Settings come from the preset for the
      architecture and OS you pick.
    </p>
    <MTextInput v-model="name" label="Name" placeholder="My VM" data-test="name" />
    <div class="create__row">
      <MSelect
        :model-value="arch"
        label="Architecture"
        :options="archOptions"
        data-test="arch"
        @update:model-value="setArch"
      />
      <MSelect
        :model-value="os"
        label="Operating system"
        :options="osOptions"
        data-test="os"
        @update:model-value="setOs"
      />
    </div>
    <div class="create__row">
      <MNumberInput v-model="cores" label="CPU cores" :min="1" data-test="cores" />
      <MNumberInput v-model="memoryMib" label="Memory" unit="MB" :min="64" data-test="memory" />
      <MNumberInput
        v-model="diskGib"
        label="New disk"
        unit="GB"
        :min="0"
        hint="0 = no disk"
        data-test="disk"
      />
    </div>
    <p v-if="error" class="create__error" role="alert" data-test="create-error">{{ error }}</p>
    <div class="create__actions">
      <MButton data-test="cancel" @click="$emit('cancel')">Cancel</MButton>
      <MButton
        variant="primary"
        type="submit"
        :loading="busy"
        :disabled="!preset"
        data-test="create"
      >
        Create
      </MButton>
    </div>
  </form>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapActions } from 'pinia'
import MButton from './ui/MButton.vue'
import MNumberInput from './ui/MNumberInput.vue'
import MSelect from './ui/MSelect.vue'
import MTextInput from './ui/MTextInput.vue'
import { call, toApiError } from '../api'
import { commands, type Arch, type OsKind, type VmPreset_Serialize } from '../bindings'
import { useVmsStore } from '../stores/vms'

/** Creates a VM from the preset for the chosen architecture and OS. */
export default defineComponent({
  name: 'CreateVmForm',
  components: { MButton, MNumberInput, MSelect, MTextInput },
  emits: ['created', 'cancel'],
  data() {
    return {
      name: '',
      arch: 'aarch64' as Arch,
      os: 'linux' as OsKind,
      cores: 2,
      memoryMib: 2048,
      diskGib: 32,
      preset: null as VmPreset_Serialize | null,
      busy: false,
      error: null as string | null,
      archOptions: [
        { value: 'aarch64', label: 'ARM (AArch64)' },
        { value: 'x86_64', label: 'x86_64' },
      ],
      osOptions: [
        { value: 'linux', label: 'Linux' },
        { value: 'windows', label: 'Windows' },
        { value: 'other', label: 'Other' },
      ],
    }
  },
  created() {
    void this.loadPreset()
  },
  methods: {
    ...mapActions(useVmsStore, ['create']),
    setArch(value: string | number) {
      this.arch = value as Arch
      void this.loadPreset()
    },
    setOs(value: string | number) {
      this.os = value as OsKind
      void this.loadPreset()
    },
    /** Loads the preset for arch + OS and resets cores, memory and disk size to it. */
    async loadPreset() {
      try {
        const preset = await call(commands.vmPreset, this.arch, this.os)
        this.preset = preset
        this.cores = preset.config.system.cores
        this.memoryMib = preset.config.system.memory_mib
        this.diskGib = preset.disk_gib
      } catch (error) {
        this.error = toApiError(error).message
      }
    },
    async submit() {
      if (!this.preset) return
      const base = this.preset.config
      const config = {
        ...base,
        name: this.name.trim() || base.name,
        system: { ...base.system, cores: this.cores, memory_mib: this.memoryMib },
      }
      this.busy = true
      this.error = null
      try {
        const entry = await this.create(
          config,
          this.diskGib > 0 ? { size_gib: this.diskGib } : null,
        )
        this.name = ''
        this.$emit('created', entry)
      } catch (error) {
        this.error = toApiError(error).message
      } finally {
        this.busy = false
      }
    },
  },
})
</script>

<style scoped>
.create {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}
.create__intro {
  margin: 0;
  color: var(--text-muted);
  font-size: var(--text-sm);
}
.create__row {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(140px, 1fr));
  gap: var(--space-3);
}
.create__error {
  margin: 0;
  color: var(--danger);
  font-size: var(--text-sm);
}
.create__actions {
  display: flex;
  justify-content: flex-end;
  gap: var(--space-2);
}
</style>
