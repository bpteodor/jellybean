<template>
  <div class="step">
    <h3 class="step__title">What should it boot from?</h3>
    <div class="step__choices" role="radiogroup" aria-label="Boot media" @keydown="onRadioKeys">
      <WizardChoice
        title="Installer or live ISO"
        description="An .iso to install the OS from, or a live system to try. It goes in the VM's CD drive."
        :selected="bootKind === 'iso'"
        data-test="boot-iso"
        @select="bootKind = 'iso'"
      >
        <template #icon><Disc /></template>
        <template v-if="bootKind === 'iso'" #extra>
          <span class="boot__file">
            <code v-if="isoPath" data-test="iso-path">{{ fileName(isoPath) }}</code>
            <span v-else class="boot__none">No file chosen</span>
            <MButton size="sm" data-test="choose-iso" @click="chooseIso">Choose ISO…</MButton>
          </span>
        </template>
      </WizardChoice>
      <WizardChoice
        title="Existing disk image"
        description="A disk from another VM (.qcow2, .img, .vmdk, .vdi, .vhdx). It is copied into the VM; the original stays untouched."
        :selected="bootKind === 'import'"
        data-test="boot-import"
        @select="bootKind = 'import'"
      >
        <template #icon><HardDrive /></template>
        <template v-if="bootKind === 'import'" #extra>
          <span class="boot__file">
            <code v-if="importPath" data-test="import-path">{{ fileName(importPath) }}</code>
            <span v-else class="boot__none">No file chosen</span>
            <MButton size="sm" data-test="choose-disk" @click="chooseDisk">Choose disk…</MButton>
          </span>
        </template>
      </WizardChoice>
      <WizardChoice
        title="Nothing for now"
        description="Create an empty VM and attach an ISO later from its context menu."
        :selected="bootKind === 'none'"
        data-test="boot-none"
        @select="bootKind = 'none'"
      >
        <template #icon><CircleSlash /></template>
      </WizardChoice>
    </div>

    <section v-if="draft && draft.os === 'windows'" class="boot__drivers" data-test="drivers">
      <h4 class="boot__subtitle">Drivers ISO <span class="boot__optional">optional</span></h4>
      <p class="boot__hint">
        Windows has no built-in drivers for VirtIO networking{{
          draft.arch === 'aarch64' ? ' or the VirtIO GPU' : ''
        }}. Add the <strong>virtio-win</strong> ISO (Fedora's VirtIO drivers for Windows) as a
        second CD drive and install them from it once Windows is up.
      </p>
      <span class="boot__file">
        <code v-if="driversPath" data-test="drivers-path">{{ fileName(driversPath) }}</code>
        <span v-else class="boot__none">No file chosen</span>
        <MButton size="sm" data-test="choose-drivers" @click="chooseDrivers">Choose ISO…</MButton>
        <MButton
          v-if="driversPath"
          size="sm"
          variant="ghost"
          data-test="clear-drivers"
          @click="driversPath = null"
          >Remove</MButton
        >
      </span>
    </section>

    <div v-if="draft && draft.arch === 'x86_64'" class="boot__firmware">
      <MSelect
        :model-value="draft.system.firmware"
        label="Firmware"
        :options="firmwareOptions"
        hint="UEFI suits modern systems; BIOS (SeaBIOS) is for older ones."
        data-test="boot-firmware"
        @update:model-value="setFirmware"
      />
    </div>
  </div>
</template>

<script lang="ts">
import { onRadioGroupKeydown } from '../../ui/radioGroup'
import { defineComponent } from 'vue'
import { mapState, mapWritableState } from 'pinia'
import { open } from '@tauri-apps/plugin-dialog'
import { CircleSlash, Disc, HardDrive } from 'lucide-vue-next'
import type { Firmware } from '../../../bindings'
import { useWizardStore } from '../../../stores/wizard'
import { DISK_FILTERS, ISO_FILTERS } from '../../../vmActions'
import MButton from '../../ui/MButton.vue'
import MSelect from '../../ui/MSelect.vue'
import WizardChoice from '../WizardChoice.vue'

/** Step 3: an ISO, an existing disk image, or nothing; a drivers ISO for Windows; firmware for x86 VMs. */
export default defineComponent({
  name: 'BootStep',
  components: { CircleSlash, Disc, HardDrive, MButton, MSelect, WizardChoice },
  data() {
    return {
      firmwareOptions: [
        { value: 'uefi', label: 'UEFI' },
        { value: 'bios', label: 'BIOS (SeaBIOS)' },
      ],
    }
  },
  computed: {
    ...mapWritableState(useWizardStore, ['bootKind', 'isoPath', 'importPath', 'driversPath']),
    ...mapState(useWizardStore, ['draft']),
  },
  methods: {
    onRadioKeys: onRadioGroupKeydown,
    fileName(path: string): string {
      return path.split(/[\\/]/).pop() ?? path
    },
    async chooseIso() {
      const path = await open({ multiple: false, directory: false, filters: ISO_FILTERS })
      if (typeof path === 'string') this.isoPath = path
    },
    async chooseDrivers() {
      const path = await open({ multiple: false, directory: false, filters: ISO_FILTERS })
      if (typeof path === 'string') this.driversPath = path
    },
    async chooseDisk() {
      const path = await open({ multiple: false, directory: false, filters: DISK_FILTERS })
      if (typeof path === 'string') this.importPath = path
    },
    setFirmware(value: string | number) {
      if (this.draft) this.draft.system.firmware = value as Firmware
    },
  },
})
</script>

<style src="./step.css" scoped></style>
<style scoped>
.boot__file {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  margin-top: var(--space-2);
  min-width: 0;
}
.boot__file code {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.boot__none {
  color: var(--text-faint);
  font-size: var(--text-base);
}
.boot__firmware {
  max-width: 320px;
}
.boot__drivers {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}
.boot__subtitle {
  margin: 0;
  font-size: var(--text-base);
  font-weight: var(--weight-semibold);
}
.boot__optional {
  margin-left: var(--space-2);
  color: var(--text-faint);
  font-size: var(--text-sm);
  font-weight: var(--weight-regular);
}
.boot__hint {
  margin: 0;
  color: var(--text-muted);
  font-size: var(--text-sm);
}
</style>
