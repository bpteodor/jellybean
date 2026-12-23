<template>
  <div v-if="draft" class="tab">
    <p v-if="!draft.drives.length" class="tab__empty">This VM has no drives.</p>
    <ul v-else class="drives">
      <li
        v-for="drive in draft.drives"
        :key="drive.id"
        class="drives__item"
        :data-test="`set-drive-${drive.id}`"
      >
        <div class="drives__row">
          <component :is="drive.kind === 'cdrom' ? 'Disc' : 'HardDrive'" aria-hidden="true" />
          <div class="drives__text">
            <span class="drives__name" :title="drive.path ?? ''">{{ fileName(drive.path) }}</span>
            <span class="tab__hint">{{ meta(drive) }}</span>
          </div>
          <MSelect
            v-model="drive.interface"
            :aria-label="`Interface of ${drive.id}`"
            :options="drive.kind === 'cdrom' ? cdInterfaces : diskInterfaces"
            :disabled="locked"
          />
          <span class="drives__actions">
            <template v-if="drive.kind === 'cdrom'">
              <MButton
                size="sm"
                :disabled="locked"
                :data-test="`choose-${drive.id}`"
                @click="chooseIso(drive)"
              >
                Choose ISO…
              </MButton>
              <MButton
                v-if="drive.path"
                size="sm"
                variant="ghost"
                :disabled="locked"
                :data-test="`eject-${drive.id}`"
                @click="drive.path = null"
              >
                Eject
              </MButton>
              <MIconButton
                label="Remove CD drive"
                size="sm"
                :disabled="locked"
                :data-test="`remove-${drive.id}`"
                @click="removeCdrom(drive.id)"
              >
                <Trash2 />
              </MIconButton>
            </template>
            <template v-else>
              <MButton
                size="sm"
                :disabled="!!diskChangesBlocked"
                :data-test="`resize-${drive.id}`"
                @click="startResize(drive.id)"
              >
                Resize…
              </MButton>
              <MIconButton
                label="Remove disk"
                size="sm"
                :disabled="!!diskChangesBlocked"
                :data-test="`remove-${drive.id}`"
                @click="removing = drive"
              >
                <Trash2 />
              </MIconButton>
            </template>
          </span>
        </div>
        <form
          v-if="resizing === drive.id"
          class="drives__form"
          :data-test="`resize-form-${drive.id}`"
          @submit.prevent="resize(drive.id)"
        >
          <MNumberInput
            v-model="resizeGib"
            label="New size"
            unit="GB"
            :min="minResize(drive.id)"
            hint="Disks can only grow. Enlarge the partition inside the guest afterwards."
          />
          <MButton type="submit" variant="primary" size="sm" :loading="saving">Resize</MButton>
          <MButton size="sm" variant="ghost" @click="resizing = null">Cancel</MButton>
        </form>
      </li>
    </ul>

    <div class="drives__add">
      <form v-if="adding" class="drives__form" data-test="add-disk-form" @submit.prevent="addDisk">
        <MNumberInput v-model="newGib" label="Size" unit="GB" :min="1" />
        <MSelect
          v-model="newInterface"
          label="Interface"
          :options="diskInterfaces"
          class="drives__iface"
        />
        <MButton type="submit" variant="primary" size="sm" :loading="saving">Add disk</MButton>
        <MButton size="sm" variant="ghost" @click="adding = false">Cancel</MButton>
      </form>
      <template v-else>
        <MButton
          size="sm"
          :disabled="!!diskChangesBlocked"
          data-test="add-disk"
          @click="adding = true"
        >
          <template #icon><Plus /></template>
          New disk…
        </MButton>
        <MButton size="sm" :disabled="locked" data-test="add-cd" @click="addCdrom()">
          <template #icon><Plus /></template>
          CD drive
        </MButton>
      </template>
      <span v-if="diskChangesBlocked" class="tab__hint" data-test="disk-blocked">
        {{ diskChangesBlocked }}
      </span>
    </div>
    <p class="tab__hint">
      New, removed and resized disks change at once; CD drives and interfaces are saved with Save.
    </p>

    <MConfirmDialog
      :open="removing !== null"
      :title="`Remove ${removing?.id}?`"
      :message="removeMessage"
      confirm-label="Remove"
      danger
      @confirm="remove"
      @update:open="removing = null"
    />
  </div>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapActions, mapState } from 'pinia'
import { open } from '@tauri-apps/plugin-dialog'
import { Disc, HardDrive, Plus, Trash2 } from 'lucide-vue-next'
import type { DriveInterface, Drive_Serialize } from '../../../bindings'
import { formatBytes } from '../../../format'
import { useSettingsStore } from '../../../stores/settings'
import { useVmsStore } from '../../../stores/vms'
import { ISO_FILTERS } from '../../../vmActions'
import MButton from '../../ui/MButton.vue'
import MConfirmDialog from '../../ui/MConfirmDialog.vue'
import MIconButton from '../../ui/MIconButton.vue'
import MNumberInput from '../../ui/MNumberInput.vue'
import MSelect from '../../ui/MSelect.vue'
import { CD_INTERFACE_OPTIONS, fileName, INTERFACE_OPTIONS } from '../options'

const GIB = 1024 ** 3

/** The VM's disks and CD drives: interfaces, media, adding, removing and resizing. */
export default defineComponent({
  name: 'DrivesTab',
  components: {
    Disc,
    HardDrive,
    MButton,
    MConfirmDialog,
    MIconButton,
    MNumberInput,
    MSelect,
    Plus,
    Trash2,
  },
  data() {
    return {
      diskInterfaces: INTERFACE_OPTIONS,
      cdInterfaces: CD_INTERFACE_OPTIONS,
      adding: false,
      newGib: 32,
      newInterface: 'virtio' as DriveInterface,
      resizing: null as string | null,
      resizeGib: 0,
      removing: null as Drive_Serialize | null,
    }
  },
  computed: {
    ...mapState(useSettingsStore, ['draft', 'locked', 'vmId', 'saving', 'diskChangesBlocked']),
    ...mapState(useVmsStore, { statuses: 'drives' }),
    removeMessage(): string {
      const d = this.removing
      if (!d) return ''
      const inside = !!d.path && !d.path.startsWith('/')
      return inside
        ? `Its image ${fileName(d.path)} moves to the Trash, with everything the guest stored on it.`
        : 'The image file stays where it is.'
    },
  },
  methods: {
    ...mapActions(useSettingsStore, ['addCdrom', 'removeCdrom']),
    fileName,
    sizeOf(driveId: string): number | null {
      const status = this.vmId ? this.statuses[this.vmId] : undefined
      return status?.find((s) => s.drive_id === driveId)?.info?.virtual_size ?? null
    },
    meta(drive: Drive_Serialize): string {
      const kind = drive.kind === 'cdrom' ? 'CD/DVD' : 'Disk'
      const size = drive.kind === 'disk' ? this.sizeOf(drive.id) : null
      return [kind, drive.id, size !== null ? formatBytes(size) : null].filter(Boolean).join(' · ')
    },
    minResize(driveId: string): number {
      const size = this.sizeOf(driveId)
      return size ? Math.ceil(size / GIB) : 1
    },
    startResize(driveId: string) {
      this.resizing = driveId
      this.resizeGib = this.minResize(driveId) + 16
    },
    async chooseIso(drive: Drive_Serialize) {
      const path = await open({ multiple: false, directory: false, filters: ISO_FILTERS })
      if (typeof path === 'string') drive.path = path
    },
    async addDisk() {
      if (await useSettingsStore().addDisk(this.newInterface, this.newGib)) this.adding = false
    },
    async resize(driveId: string) {
      if (await useSettingsStore().resizeDisk(driveId, this.resizeGib)) this.resizing = null
    },
    async remove() {
      const drive = this.removing
      this.removing = null
      if (drive) await useSettingsStore().removeDrive(drive.id)
    },
  },
})
</script>

<style src="./tab.css" scoped></style>
<style scoped>
.drives {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}
.drives__item {
  padding: var(--space-2) var(--space-3);
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  background: var(--surface-raised);
}
.drives__row {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr) 130px 220px;
  align-items: center;
  gap: var(--space-3);
}
.drives__row :deep(select) {
  width: 100%;
}
.drives__row > svg {
  width: 18px;
  height: 18px;
  color: var(--text-muted);
}
.drives__text {
  display: flex;
  flex-direction: column;
  min-width: 0;
}
.drives__name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-weight: var(--weight-medium);
}
.drives__actions {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: var(--space-1);
  min-width: 150px;
}
.drives__form {
  display: flex;
  align-items: flex-end;
  flex-wrap: wrap;
  gap: var(--space-3);
  margin-top: var(--space-3);
}
.drives__form :deep(.m-field) {
  width: 160px;
}
.drives__add {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: var(--space-2);
}
.drives__add .drives__form {
  margin-top: 0;
}
</style>
