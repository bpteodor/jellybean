<template>
  <div v-if="draft" class="tab">
    <div class="tab__grid">
      <MSelect
        v-model="draft.display.device"
        label="Display device"
        :options="devices"
        :disabled="locked"
        :hint="deviceHint"
        data-test="set-display"
      />
      <div class="tab__toggle">
        <MToggle
          v-model="draft.display.vnc"
          label="Screen over VNC"
          :disabled="locked"
          data-test="set-vnc"
        />
        <span class="tab__hint">Needed for the console window. Off = headless.</span>
      </div>
    </div>
  </div>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapState } from 'pinia'
import { useSettingsStore } from '../../../stores/settings'
import MSelect from '../../ui/MSelect.vue'
import MToggle from '../../ui/MToggle.vue'
import { displayOptions, type Option } from '../options'

/** The display device and whether the screen is served. */
export default defineComponent({
  name: 'DisplayTab',
  components: { MSelect, MToggle },
  computed: {
    ...mapState(useSettingsStore, ['draft', 'locked']),
    deviceHint(): string {
      const hints: Record<string, string> = {
        'virtio-gpu-pci': 'Fast; needs VirtIO GPU drivers (built into Linux).',
        'virtio-vga': 'Fast, and works before drivers load (installers, BIOS).',
        VGA: 'Works everywhere, slower. Good for older systems.',
        ramfb: 'A plain framebuffer: for firmware and systems without VirtIO GPU.',
      }
      return hints[this.draft?.display.device ?? ''] ?? ''
    },
    devices(): Option[] {
      return this.draft ? displayOptions(this.draft.arch, this.draft.display.device) : []
    },
  },
})
</script>

<style src="./tab.css" scoped></style>
