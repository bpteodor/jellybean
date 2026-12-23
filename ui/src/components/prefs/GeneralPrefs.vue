<template>
  <div v-if="prefs" class="tab">
    <MSelect
      :model-value="prefs.theme"
      label="Appearance"
      :options="themeOptions"
      hint="System follows the appearance set in macOS."
      class="prefs__narrow"
      data-test="pref-theme"
      @update:model-value="setTheme"
    />

    <section class="prefs__section">
      <h3 class="tab__label">New virtual machines</h3>
      <div class="tab__toggle">
        <MToggle
          :model-value="custom"
          label="Use my own cores and memory"
          data-test="pref-custom-defaults"
          @update:model-value="setCustom"
        />
        <span class="tab__hint">
          Off: each operating system's suggestion (Linux 2 cores and 2 GB, Windows 4 cores and 4
          GB). On: these values for every new VM, but never below what Windows 11 needs.
        </span>
      </div>
      <template v-if="custom">
        <MSlider
          v-model="cores"
          label="CPU cores"
          :min="1"
          :max="hostCpus"
          :format="coresText"
          :hint="`This Mac has ${hostCpus} cores.`"
          data-test="pref-cores"
        />
        <MSlider
          v-model="memory"
          label="Memory"
          :min="minMemory"
          :max="maxMemory"
          :step="256"
          :format="memoryText"
          :hint="`Up to ${memoryText(maxMemory)} — 80 % of this Mac.`"
          data-test="pref-memory"
        />
      </template>
    </section>
  </div>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapActions, mapState } from 'pinia'
import type { Theme } from '../../bindings'
import { usePrefsStore } from '../../stores/prefs'
import { useVmsStore } from '../../stores/vms'
import { MIN_MEMORY_MIB } from '../../stores/wizard'
import MSelect from '../ui/MSelect.vue'
import MSlider from '../ui/MSlider.vue'
import MToggle from '../ui/MToggle.vue'
import { memoryText } from '../wizard/steps/HardwareStep.vue'

const SAVE_DELAY_MS = 400
const FALLBACK_CORES = 2
const FALLBACK_MEMORY = 2048

/** Appearance and the defaults for new VMs. Changes are saved as they happen. */
export default defineComponent({
  name: 'GeneralPrefs',
  components: { MSelect, MSlider, MToggle },
  data() {
    return {
      themeOptions: [
        { value: 'system', label: 'System' },
        { value: 'light', label: 'Light' },
        { value: 'dark', label: 'Dark' },
      ],
      minMemory: MIN_MEMORY_MIB,
      cores: FALLBACK_CORES,
      memory: FALLBACK_MEMORY,
      timer: null as ReturnType<typeof setTimeout> | null,
    }
  },
  computed: {
    ...mapState(usePrefsStore, ['prefs']),
    ...mapState(useVmsStore, ['hostInfo']),
    custom(): boolean {
      return this.prefs?.default_cores != null || this.prefs?.default_memory_mib != null
    },
    hostCpus(): number {
      return this.hostInfo?.resources.cpu_count ?? 4
    },
    maxMemory(): number {
      const mib = this.hostInfo?.resources.memory_mib ?? 8192
      return Math.floor((mib * 0.8) / 256) * 256
    },
  },
  watch: {
    prefs: {
      immediate: true,
      handler() {
        this.cores = this.prefs?.default_cores ?? FALLBACK_CORES
        this.memory = this.prefs?.default_memory_mib ?? FALLBACK_MEMORY
      },
    },
    cores() {
      this.saveSoon()
    },
    memory() {
      this.saveSoon()
    },
  },
  beforeUnmount() {
    this.flush()
  },
  methods: {
    ...mapActions(usePrefsStore, { savePrefs: 'update' }),
    memoryText,
    coresText(n: number): string {
      return n === 1 ? '1 core' : `${n} cores`
    },
    setTheme(theme: string | number) {
      void this.savePrefs({ theme: theme as Theme })
    },
    setCustom(on: boolean) {
      void this.savePrefs(
        on
          ? { default_cores: this.cores, default_memory_mib: this.memory }
          : { default_cores: null, default_memory_mib: null },
      )
    },
    /** Sliders save once they rest, not on every step of a drag. */
    saveSoon() {
      if (!this.custom) return
      if (
        this.prefs?.default_cores === this.cores &&
        this.prefs?.default_memory_mib === this.memory
      )
        return
      if (this.timer) clearTimeout(this.timer)
      this.timer = setTimeout(() => this.flush(), SAVE_DELAY_MS)
    },
    flush() {
      if (!this.timer) return
      clearTimeout(this.timer)
      this.timer = null
      void this.savePrefs({ default_cores: this.cores, default_memory_mib: this.memory })
    },
  },
})
</script>

<style src="../settings/tabs/tab.css" scoped></style>
<style src="./prefs.css" scoped></style>
