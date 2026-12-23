<template>
  <div class="step">
    <h3 class="step__title">Storage</h3>
    <template v-if="bootKind === 'import'">
      <p class="step__lead" data-test="storage-imported">
        The VM uses the imported disk <code>{{ importName }}</code> as it is, so no new disk is
        made. You can resize it or add more disks later in its settings.
      </p>
    </template>
    <template v-else>
      <p class="step__lead">
        A new disk for the VM. It takes space on your Mac only as the guest writes to it, up to this
        size.
      </p>
      <div class="storage__size">
        <MNumberInput
          v-model="diskGib"
          label="Disk size"
          unit="GB"
          :min="1"
          :max="maxGib"
          :error="error"
          data-test="storage-size"
        />
        <div class="storage__presets" role="group" aria-label="Common sizes">
          <MButton
            v-for="size in presets"
            :key="size"
            size="sm"
            :variant="diskGib === size ? 'inverse' : 'secondary'"
            :disabled="freeGib !== null && size > freeGib"
            :data-test="`storage-preset-${size}`"
            @click="diskGib = size"
          >
            {{ size }} GB
          </MButton>
        </div>
      </div>
      <p class="storage__free" data-test="storage-free">
        <template v-if="freeGib !== null">{{ freeGib }} GB free where VMs are stored.</template>
        <template v-else>Free space unknown.</template>
      </p>
    </template>
  </div>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapState, mapWritableState } from 'pinia'
import { useWizardStore } from '../../../stores/wizard'
import MButton from '../../ui/MButton.vue'
import MNumberInput from '../../ui/MNumberInput.vue'

/** Step 5: size of the new disk, checked against the free space; skipped for an imported disk. */
export default defineComponent({
  name: 'StorageStep',
  components: { MButton, MNumberInput },
  data() {
    return { presets: [32, 64, 128, 256] }
  },
  computed: {
    ...mapWritableState(useWizardStore, ['diskGib']),
    ...mapState(useWizardStore, ['bootKind', 'importPath', 'freeGib']),
    importName(): string {
      return this.importPath?.split(/[\\/]/).pop() ?? ''
    },
    /** Cap the input at 16 TB, and at the free space when it is known. */
    maxGib(): number {
      return this.freeGib === null ? 16384 : Math.max(1, Math.min(16384, this.freeGib))
    },
    error(): string {
      if (!(this.diskGib >= 1)) return 'Give the disk at least 1 GB.'
      if (this.freeGib !== null && this.diskGib > this.freeGib)
        return `Only ${this.freeGib} GB are free.`
      return ''
    },
  },
})
</script>

<style src="./step.css" scoped></style>
<style scoped>
.storage__size {
  display: flex;
  align-items: flex-end;
  flex-wrap: wrap;
  gap: var(--space-4);
}
.storage__size :deep(.m-field) {
  width: 200px;
}
.storage__presets {
  display: flex;
  gap: var(--space-2);
  padding-bottom: 1px;
}
.storage__free {
  margin: 0;
  color: var(--text-muted);
  font-size: var(--text-base);
}
</style>
