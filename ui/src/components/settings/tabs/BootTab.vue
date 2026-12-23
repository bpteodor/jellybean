<template>
  <div v-if="draft" class="tab">
    <MSelect
      v-model="draft.system.firmware"
      label="Firmware"
      :options="firmware"
      :disabled="locked"
      :hint="firmwareHint"
      class="boot__firmware"
      data-test="set-firmware"
    />
    <section class="tab__readonly" data-test="boot-security">
      <h2 class="tab__label">Security</h2>
      <div class="tab__toggle">
        <MToggle
          v-model="draft.system.secure_boot"
          label="Secure Boot"
          :disabled="locked || !secureBootAllowed"
          data-test="set-secure-boot"
        />
        <span class="tab__hint" data-test="secure-boot-hint">{{ secureBootHint }}</span>
      </div>
      <div class="tab__toggle">
        <MToggle
          v-model="draft.system.tpm"
          label="TPM 2.0"
          :disabled="locked"
          data-test="set-tpm"
        />
        <span class="tab__hint" data-test="tpm-hint">{{ tpmHint }}</span>
      </div>
    </section>
    <section class="tab__readonly">
      <h2 class="tab__label">Boot order</h2>
      <span class="tab__hint">
        The VM tries these from the top. Drag to reorder, or use the arrows. Empty drives are
        skipped.
      </span>
      <ol class="boot__list" data-test="boot-order">
        <li
          v-for="(drive, index) in draft.drives"
          :key="drive.id"
          class="boot__item"
          :class="{
            'boot__item--empty': !drive.path,
            'boot__item--dragging': dragging === index,
            'boot__item--over': over === index && dragging !== index,
          }"
          :draggable="!locked"
          :data-test="`boot-${drive.id}`"
          @dragstart="onDragStart($event, index)"
          @dragover.prevent="over = index"
          @dragleave="over = over === index ? null : over"
          @drop.prevent="onDrop(index)"
          @dragend="dragging = over = null"
        >
          <GripVertical class="boot__grip" aria-hidden="true" />
          <span class="boot__num">{{ index + 1 }}</span>
          <component :is="drive.kind === 'cdrom' ? 'Disc' : 'HardDrive'" aria-hidden="true" />
          <span class="boot__name">
            {{ fileName(drive.path) }}
            <span class="tab__hint">
              {{ drive.kind === 'cdrom' ? 'CD/DVD' : 'Disk' }} · {{ drive.id }}
              <template v-if="!drive.path"> · empty, skipped</template>
            </span>
          </span>
          <span class="boot__moves">
            <MIconButton
              label="Move up"
              size="sm"
              :disabled="locked || index === 0"
              :data-test="`boot-up-${drive.id}`"
              @click="moveDrive(index, index - 1)"
            >
              <ArrowUp />
            </MIconButton>
            <MIconButton
              label="Move down"
              size="sm"
              :disabled="locked || index === draft.drives.length - 1"
              :data-test="`boot-down-${drive.id}`"
              @click="moveDrive(index, index + 1)"
            >
              <ArrowDown />
            </MIconButton>
          </span>
        </li>
      </ol>
      <p v-if="!draft.drives.length" class="tab__empty">No drives to boot from.</p>
    </section>
  </div>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapActions, mapState } from 'pinia'
import { ArrowDown, ArrowUp, Disc, GripVertical, HardDrive } from 'lucide-vue-next'
import { useSettingsStore } from '../../../stores/settings'
import { useVmsStore } from '../../../stores/vms'
import MIconButton from '../../ui/MIconButton.vue'
import MSelect from '../../ui/MSelect.vue'
import MToggle from '../../ui/MToggle.vue'
import { fileName, firmwareOptions, secureBootSupport, type Option } from '../options'

/** Firmware, Secure Boot and TPM, and the boot order (= the order of the drives). */
export default defineComponent({
  name: 'BootTab',
  components: { ArrowDown, ArrowUp, Disc, GripVertical, HardDrive, MIconButton, MSelect, MToggle },
  data() {
    return { dragging: null as number | null, over: null as number | null }
  },
  computed: {
    ...mapState(useSettingsStore, ['draft', 'locked']),
    ...mapState(useVmsStore, ['hostInfo']),
    secureBoot() {
      return this.draft ? secureBootSupport(this.hostInfo, this.draft.arch) : null
    },
    /** Off is always allowed; on needs UEFI and firmware that has it (unknown host = allow). */
    secureBootAllowed(): boolean {
      if (!this.draft) return false
      if (this.draft.system.secure_boot) return true
      return this.draft.system.firmware === 'uefi' && this.secureBoot?.available !== false
    },
    secureBootHint(): string {
      if (!this.draft) return ''
      if (this.draft.system.firmware !== 'uefi') return 'Needs UEFI firmware.'
      const arch = this.draft.arch === 'aarch64' ? 'ARM' : 'x86'
      if (this.secureBoot?.available === false) {
        return `This QEMU has no Secure Boot firmware for ${arch} VMs.`
      }
      return this.secureBoot?.enrolledKeys
        ? 'Boots the Secure Boot firmware. New VMs get the standard keys enrolled.'
        : 'Boots the Secure Boot firmware in setup mode: no keys are enrolled, so ' +
            'it is available (enough for Windows 11 setup) but not enforced.'
    },
    tpmHint(): string {
      if (this.hostInfo && !this.hostInfo.swtpm) {
        return (
          'swtpm is not installed, so a VM with a TPM will not start. ' +
          'Install it with: brew install swtpm'
        )
      }
      return 'A software TPM (swtpm), needed by Windows 11. Its state stays with the VM.'
    },
    firmware(): Option[] {
      return this.draft ? firmwareOptions(this.draft.arch) : []
    },
    firmwareHint(): string {
      return this.draft?.arch === 'x86_64'
        ? 'UEFI suits modern systems; BIOS (SeaBIOS) is for older ones.'
        : 'ARM VMs always boot with UEFI.'
    },
  },
  watch: {
    'draft.system.firmware'(firmware: string) {
      // BIOS has no Secure Boot.
      if (firmware !== 'uefi' && this.draft) this.draft.system.secure_boot = false
    },
  },
  methods: {
    ...mapActions(useSettingsStore, ['moveDrive']),
    fileName,
    onDragStart(event: DragEvent, index: number) {
      this.dragging = index
      event.dataTransfer?.setData('text/plain', String(index))
      if (event.dataTransfer) event.dataTransfer.effectAllowed = 'move'
    },
    onDrop(index: number) {
      if (this.dragging !== null) this.moveDrive(this.dragging, index)
      this.dragging = this.over = null
    },
  },
})
</script>

<style src="./tab.css" scoped></style>
<style scoped>
.boot__firmware {
  max-width: 300px;
}
.boot__list {
  list-style: none;
  margin: var(--space-2) 0 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}
.boot__item {
  display: grid;
  grid-template-columns: auto auto auto minmax(0, 1fr) auto;
  align-items: center;
  gap: var(--space-3);
  padding: var(--space-2) var(--space-3);
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  background: var(--surface-raised);
}
.boot__item[draggable='true'] {
  cursor: grab;
}
.boot__item--empty {
  color: var(--text-muted);
}
.boot__item--dragging {
  opacity: 0.5;
}
.boot__item--over {
  border-color: var(--primary);
  box-shadow: inset 0 0 0 1px var(--primary);
}
.boot__item > svg {
  width: 18px;
  height: 18px;
  color: var(--text-muted);
}
.boot__grip {
  color: var(--text-faint);
}
.boot__num {
  min-width: 1.2em;
  color: var(--text-muted);
  font-family: var(--font-mono);
  font-size: var(--text-sm);
  text-align: right;
}
.boot__name {
  display: flex;
  flex-direction: column;
  min-width: 0;
  overflow: hidden;
  font-weight: var(--weight-medium);
  text-overflow: ellipsis;
  white-space: nowrap;
}
.boot__name .tab__hint {
  font-weight: var(--weight-regular);
}
.boot__moves {
  display: flex;
  gap: 2px;
}
</style>
