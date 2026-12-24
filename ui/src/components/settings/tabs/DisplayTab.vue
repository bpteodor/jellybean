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
    <section class="tab__readonly" data-test="display-keyboard">
      <h2 class="tab__label">Keyboard</h2>
      <div class="tab__grid">
        <MSelect
          v-model="draft.display.keyboard_input"
          label="Keys typed"
          :options="inputOptions"
          :disabled="locked"
          :hint="inputHint"
          data-test="set-keyboard-input"
        />
        <MSelect
          v-model="draft.display.keyboard_layout"
          label="Guest keyboard layout"
          :options="layouts"
          :disabled="locked"
          hint="The layout set inside the guest. Used for characters and Type Clipboard."
          data-test="set-keyboard-layout"
        />
      </div>
    </section>
  </div>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapState } from 'pinia'
import { useSettingsStore } from '../../../stores/settings'
import MSelect from '../../ui/MSelect.vue'
import MToggle from '../../ui/MToggle.vue'
import {
  KEYBOARD_INPUT_OPTIONS,
  displayOptions,
  keyboardLayoutOptions,
  type Option,
} from '../options'

/** The display device, whether the screen is served, and how keys reach the guest. */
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
    inputOptions(): Option[] {
      return KEYBOARD_INPUT_OPTIONS
    },
    inputHint(): string {
      return this.draft?.display.keyboard_input === 'characters'
        ? 'You get the character you type on the Mac, if the guest’s layout below has it.'
        : 'Keys go by position; the guest’s layout decides the character. Best when it matches the Mac’s.'
    },
    layouts(): Option[] {
      return keyboardLayoutOptions(this.draft?.display.keyboard_layout ?? 'en-us')
    },
    devices(): Option[] {
      return this.draft ? displayOptions(this.draft.arch, this.draft.display.device) : []
    },
  },
})
</script>

<style src="./tab.css" scoped></style>
