<template>
  <!-- novalidate: the backend validates (with clear messages); the browser's step check would
       reject values like 2048 for min=64 step=256. -->
  <form class="create" data-test="create-form" novalidate @submit.prevent="submit">
    <h2>New VM</h2>
    <div class="row">
      <label class="field grow">
        <span class="label">Name</span>
        <input v-model="name" type="text" placeholder="My VM" data-test="name" />
      </label>
      <label class="field">
        <span class="label">Architecture</span>
        <select v-model="arch" data-test="arch" @change="loadPreset">
          <option value="aarch64">ARM (AArch64)</option>
          <option value="x86_64">x86_64</option>
        </select>
      </label>
      <label class="field">
        <span class="label">OS</span>
        <select v-model="os" data-test="os" @change="loadPreset">
          <option value="linux">Linux</option>
          <option value="windows">Windows</option>
          <option value="other">Other</option>
        </select>
      </label>
    </div>
    <div class="row">
      <NumberField v-model="cores" label="Cores" :min="1" test-id="cores" />
      <NumberField
        v-model="memoryMib"
        label="Memory"
        unit="MB"
        :min="64"
        :step="256"
        test-id="memory"
      />
      <NumberField
        v-model="diskGib"
        label="New disk"
        unit="GB (0 = none)"
        :min="0"
        test-id="disk"
      />
      <button class="btn primary" type="submit" :disabled="busy || !preset" data-test="create">
        {{ busy ? 'Creating…' : 'Create' }}
      </button>
    </div>
    <p v-if="error" class="error" role="alert" data-test="create-error">{{ error }}</p>
  </form>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapActions } from 'pinia'
import NumberField from './NumberField.vue'
import { call, toApiError } from '../api'
import { commands, type Arch, type OsKind, type VmPreset_Serialize } from '../bindings'
import { useLibraryStore } from '../stores/library'

/** Creates a VM from the preset for the chosen architecture and OS. */
export default defineComponent({
  name: 'CreateVmForm',
  components: { NumberField },
  emits: ['created'],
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
    }
  },
  created() {
    void this.loadPreset()
  },
  methods: {
    ...mapActions(useLibraryStore, ['create']),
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
  gap: 12px;
}
h2 {
  font-size: 15px;
  margin: 0;
}
.row {
  display: flex;
  flex-wrap: wrap;
  gap: 14px;
  align-items: flex-end;
}
.field {
  display: flex;
  flex-direction: column;
  gap: 4px;
  font-size: 12px;
}
.field.grow {
  flex: 1;
  min-width: 180px;
}
.label {
  color: var(--muted);
}
input,
select {
  font: inherit;
  font-size: 13px;
  padding: 4px 6px;
  border-radius: 6px;
  border: 1px solid var(--border);
  background: var(--bg);
  color: var(--text);
}
.btn {
  font: inherit;
  padding: 6px 14px;
  border-radius: 8px;
  cursor: pointer;
  border: 1px solid var(--border);
  background: var(--surface);
  color: var(--text);
}
.btn.primary {
  background: var(--text);
  color: var(--bg);
  border-color: var(--text);
}
.btn:disabled {
  opacity: 0.6;
  cursor: default;
}
.error {
  color: var(--danger);
  margin: 0;
}
</style>
