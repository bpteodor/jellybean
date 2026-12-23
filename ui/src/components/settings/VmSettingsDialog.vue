<template>
  <MDialog
    :open="vmId !== null"
    :title="title"
    size="lg"
    :persistent="saving"
    @update:open="onOpenChange"
  >
    <div v-if="draft" class="settings" data-test="vm-settings">
      <p v-if="locked" class="settings__locked" role="status" data-test="settings-locked">
        {{ originalName }} is running. Shut it down to change its settings.
      </p>
      <MTabs v-model="tab" :tabs="tabs" aria-label="Settings sections">
        <template #general>
          <div class="settings__grid">
            <MTextInput
              v-model="name"
              label="Name"
              :maxlength="120"
              :disabled="locked"
              hint="Also the name of the VM's folder."
              data-test="set-name"
            />
            <MSelect
              v-model="draft.os"
              label="Operating system"
              :options="osOptions"
              :disabled="locked"
              hint="Picks the icon and a few device defaults."
              data-test="set-os"
            />
            <div class="settings__readonly">
              <span class="settings__label">Architecture</span>
              <span>{{ archText }}</span>
              <span class="settings__hint">Fixed: disks and firmware belong to it.</span>
            </div>
          </div>
        </template>

        <template #system>
          <div class="settings__grid">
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
              :options="firmwareOptions"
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
        </template>

        <template #drives>
          <p v-if="!draft.drives.length" class="settings__empty">This VM has no drives.</p>
          <ul v-else class="settings__drives">
            <li
              v-for="drive in draft.drives"
              :key="drive.id"
              class="settings__drive"
              :data-test="`set-drive-${drive.id}`"
            >
              <component :is="drive.kind === 'cdrom' ? 'Disc' : 'HardDrive'" aria-hidden="true" />
              <div class="settings__drive-text">
                <span class="settings__drive-name">{{ driveName(drive.path) }}</span>
                <span class="settings__hint">
                  {{ drive.kind === 'cdrom' ? 'CD/DVD' : 'Disk' }} · {{ drive.id }}
                </span>
              </div>
              <MSelect
                v-model="drive.interface"
                :aria-label="`Interface of ${drive.id}`"
                :options="interfaceOptions"
                :disabled="locked"
              />
              <MButton
                v-if="drive.kind === 'cdrom' && drive.path"
                size="sm"
                variant="ghost"
                :disabled="locked"
                :data-test="`eject-${drive.id}`"
                @click="drive.path = null"
              >
                Eject
              </MButton>
              <span v-else aria-hidden="true" />
            </li>
          </ul>
          <p class="settings__hint">
            Add disks with <strong>Import Disk…</strong> and ISOs with <strong>Attach ISO…</strong>
            in the VM's context menu.
          </p>
        </template>

        <template #display>
          <div class="settings__grid">
            <MSelect
              v-model="draft.display.device"
              label="Display device"
              :options="displayOptions"
              :disabled="locked"
              data-test="set-display"
            />
            <div class="settings__toggle">
              <MToggle
                v-model="draft.display.vnc"
                label="Screen over VNC"
                :disabled="locked"
                data-test="set-vnc"
              />
              <span class="settings__hint">Needed for the console window. Off = headless.</span>
            </div>
          </div>
        </template>

        <template #network>
          <div class="settings__grid">
            <MSelect
              v-model="draft.network.mode"
              label="Network"
              :options="networkOptions"
              :disabled="locked"
              data-test="set-net-mode"
            />
            <MSelect
              v-model="draft.network.nic_model"
              label="Network card"
              :options="nicOptions"
              :disabled="locked || draft.network.mode === 'none'"
              data-test="set-nic"
            />
            <div class="settings__readonly">
              <span class="settings__label">MAC address</span>
              <code>{{ draft.network.mac }}</code>
            </div>
          </div>
        </template>
      </MTabs>
      <p v-if="error" class="settings__error" role="alert" data-test="settings-error">
        {{ error }}
      </p>
    </div>
    <template #footer>
      <MButton :disabled="saving" data-test="settings-cancel" @click="close">Cancel</MButton>
      <MButton
        variant="primary"
        :loading="saving"
        :disabled="locked || !dirty"
        data-test="settings-save"
        @click="save"
      >
        Save
      </MButton>
    </template>
  </MDialog>
</template>

<script lang="ts">
import { defineComponent, type PropType } from 'vue'
import { mapState } from 'pinia'
import { Disc, HardDrive } from 'lucide-vue-next'
import type { VmConfig_Serialize } from '../../bindings'
import { toApiError } from '../../api'
import { archLabel } from '../../format'
import { useToastsStore } from '../../stores/toasts'
import { isActive, useVmsStore } from '../../stores/vms'
import MButton from '../ui/MButton.vue'
import MDialog from '../ui/MDialog.vue'
import MNumberInput from '../ui/MNumberInput.vue'
import MSelect from '../ui/MSelect.vue'
import MTabs from '../ui/MTabs.vue'
import MTextInput from '../ui/MTextInput.vue'
import MToggle from '../ui/MToggle.vue'

type Option = { value: string; label: string }

/** Keeps `current` selectable even when it isn't one of the usual choices. */
function withCurrent(options: Option[], current: string): Option[] {
  return options.some((o) => o.value === current)
    ? options
    : [...options, { value: current, label: current }]
}

/**
 * Edits the settings of a stopped VM. Hardware can't change while QEMU runs, so everything is
 * read-only then (the backend refuses it too). The full settings window comes in M4.4.
 */
export default defineComponent({
  name: 'VmSettingsDialog',
  components: {
    Disc,
    HardDrive,
    MButton,
    MDialog,
    MNumberInput,
    MSelect,
    MTabs,
    MTextInput,
    MToggle,
  },
  props: {
    /** The VM being edited; null = closed. */
    vmId: { type: String as PropType<string | null>, default: null },
  },
  emits: ['close'],
  data() {
    return {
      tab: 'general',
      tabs: [
        { id: 'general', label: 'General' },
        { id: 'system', label: 'System' },
        { id: 'drives', label: 'Drives' },
        { id: 'display', label: 'Display' },
        { id: 'network', label: 'Network' },
      ],
      draft: null as VmConfig_Serialize | null,
      original: '',
      originalName: '',
      name: '',
      saving: false,
      error: null as string | null,
      osOptions: [
        { value: 'linux', label: 'Linux' },
        { value: 'windows', label: 'Windows' },
        { value: 'other', label: 'Other' },
      ],
      accelOptions: [
        { value: 'auto', label: 'Automatic' },
        { value: 'native', label: 'Hypervisor only' },
        { value: 'tcg', label: 'Always emulate' },
      ],
      interfaceOptions: [
        { value: 'virtio', label: 'VirtIO' },
        { value: 'nvme', label: 'NVMe' },
        { value: 'sata', label: 'SATA' },
        { value: 'usb', label: 'USB' },
      ],
      networkOptions: [
        { value: 'user', label: 'Shared (NAT)' },
        { value: 'none', label: 'No network' },
      ],
    }
  },
  computed: {
    ...mapState(useVmsStore, ['hostInfo', 'runOf', 'entryOf']),
    title(): string {
      return this.originalName ? `${this.originalName} — Settings` : 'Settings'
    },
    locked(): boolean {
      return this.vmId !== null && isActive(this.runOf(this.vmId).state.state)
    },
    dirty(): boolean {
      if (!this.draft) return false
      return JSON.stringify(this.draft) !== this.original || this.name.trim() !== this.originalName
    },
    archText(): string {
      return this.draft ? archLabel(this.draft.arch) : ''
    },
    hostCpus(): number | null {
      return this.hostInfo?.resources.cpu_count ?? null
    },
    memoryHint(): string {
      const total = this.hostInfo?.resources.memory_mib
      return total ? `Up to ${Math.floor((total * 0.8) / 1024)} GB (80 % of this Mac).` : ''
    },
    firmwareOptions(): Option[] {
      const uefi = { value: 'uefi', label: 'UEFI' }
      return this.draft?.arch === 'x86_64'
        ? [uefi, { value: 'bios', label: 'BIOS (SeaBIOS)' }]
        : [uefi]
    },
    displayOptions(): Option[] {
      if (!this.draft) return []
      const base =
        this.draft.arch === 'aarch64'
          ? [
              { value: 'virtio-gpu-pci', label: 'VirtIO GPU' },
              { value: 'ramfb', label: 'Simple framebuffer (ramfb)' },
            ]
          : [
              { value: 'virtio-vga', label: 'VirtIO VGA' },
              { value: 'VGA', label: 'Standard VGA' },
              { value: 'virtio-gpu-pci', label: 'VirtIO GPU' },
            ]
      return withCurrent(base, this.draft.display.device)
    },
    nicOptions(): Option[] {
      if (!this.draft) return []
      return withCurrent(
        [
          { value: 'virtio-net-pci', label: 'VirtIO' },
          { value: 'e1000e', label: 'Intel e1000e' },
          { value: 'e1000', label: 'Intel e1000' },
          { value: 'rtl8139', label: 'Realtek RTL8139' },
        ],
        this.draft.network.nic_model,
      )
    },
  },
  watch: {
    vmId: {
      immediate: true,
      handler() {
        this.reset()
      },
    },
  },
  methods: {
    reset() {
      this.error = null
      this.tab = 'general'
      const config = this.vmId ? this.entryOf(this.vmId)?.config : null
      if (!config) {
        this.draft = null
        return
      }
      this.original = JSON.stringify(config)
      this.draft = JSON.parse(this.original) as VmConfig_Serialize
      this.originalName = config.name
      this.name = config.name
    },
    driveName(path: string | null | undefined): string {
      return path ? (path.split(/[\\/]/).pop() ?? path) : 'Empty'
    },
    onOpenChange(open: boolean) {
      if (!open) this.close()
    },
    close() {
      if (!this.saving) this.$emit('close')
    },
    async save() {
      if (!this.draft || !this.vmId) return
      const store = useVmsStore()
      const id = this.vmId
      const name = this.name.trim()
      if (!name) {
        this.tab = 'general'
        this.error = 'The name must not be empty.'
        return
      }
      this.saving = true
      this.error = null
      try {
        // Settings first (they are validated), then the name, which renames the folder.
        if (JSON.stringify(this.draft) !== this.original) await store.update(this.draft)
        if (name !== this.originalName) await store.rename(id, name)
        useToastsStore().push({ kind: 'success', title: `Saved the settings of ${name}` })
        this.saving = false
        this.$emit('close')
      } catch (error) {
        this.error = toApiError(error).message
        this.saving = false
      }
    },
  },
})
</script>

<style scoped>
.settings {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
  min-height: 320px;
}
.settings__grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
  gap: var(--space-4);
  padding-top: var(--space-4);
}
.settings__locked {
  margin: 0;
  padding: var(--space-2) var(--space-3);
  border-radius: var(--radius-sm);
  background: var(--warning-soft);
  color: var(--text);
  font-size: var(--text-sm);
}
.settings__readonly {
  display: flex;
  flex-direction: column;
  gap: 4px;
  font-size: var(--text-sm);
}
.settings__label {
  color: var(--text-muted);
  font-size: var(--text-xs);
  font-weight: 600;
}
.settings__hint {
  color: var(--text-faint);
  font-size: var(--text-xs);
}
.settings__toggle {
  display: flex;
  flex-direction: column;
  justify-content: center;
  gap: 4px;
}
.settings__drives {
  list-style: none;
  margin: var(--space-4) 0 var(--space-3);
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}
.settings__drive {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr) 150px 72px;
  align-items: center;
  gap: var(--space-3);
  padding: var(--space-2) var(--space-3);
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
}
.settings__drive :deep(select) {
  width: 100%;
}
.settings__drive > svg {
  width: 18px;
  height: 18px;
  color: var(--text-muted);
}
.settings__drive-text {
  display: flex;
  flex-direction: column;
  min-width: 0;
}
.settings__drive-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-weight: 500;
}
.settings__empty {
  color: var(--text-muted);
  padding-top: var(--space-4);
}
.settings__error {
  margin: 0;
  color: var(--danger);
  font-size: var(--text-sm);
}
</style>
