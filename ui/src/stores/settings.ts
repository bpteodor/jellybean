import { defineStore } from 'pinia'
import { toApiError } from '../api'
import type { DriveInterface, VmConfig_Serialize } from '../bindings'
import { isActive, useVmsStore } from './vms'

export type SettingsTab =
  'general' | 'system' | 'boot' | 'drives' | 'display' | 'network' | 'sharing' | 'advanced'

export const SETTINGS_TABS: { id: SettingsTab; label: string }[] = [
  { id: 'general', label: 'General' },
  { id: 'system', label: 'System' },
  { id: 'boot', label: 'Boot' },
  { id: 'drives', label: 'Drives' },
  { id: 'display', label: 'Display' },
  { id: 'network', label: 'Network' },
  { id: 'sharing', label: 'Sharing' },
  { id: 'advanced', label: 'Advanced' },
]

function copy(config: VmConfig_Serialize): VmConfig_Serialize {
  return JSON.parse(JSON.stringify(config)) as VmConfig_Serialize
}

/**
 * The settings editor of one VM (the settings window): a draft of its config, compared with
 * the saved one. The name is edited apart from the rest because renaming moves the folder.
 */
export const useSettingsStore = defineStore('settings', {
  state: () => ({
    vmId: null as string | null,
    tab: 'general' as SettingsTab,
    /** The saved config, as last loaded or saved. */
    saved: null as VmConfig_Serialize | null,
    draft: null as VmConfig_Serialize | null,
    name: '',
    saving: false,
    error: null as string | null,
  }),
  getters: {
    /** The VM runs (or is starting / stopping): its hardware can't change now. */
    locked(): boolean {
      return this.vmId !== null && isActive(useVmsStore().runOf(this.vmId).state.state)
    },
    /** The VM is gone (deleted, or its bundle can't be read). */
    missing(): boolean {
      return useVmsStore().loaded && this.saved === null
    },
    /** Something besides the notes changed (refused while the VM runs). */
    hardwareChanged(): boolean {
      if (!this.draft || !this.saved) return false
      return (
        JSON.stringify({ ...this.draft, notes: '' }) !==
        JSON.stringify({ ...this.saved, notes: '' })
      )
    },
    notesChanged(): boolean {
      return !!this.draft && !!this.saved && this.draft.notes !== this.saved.notes
    },
    configChanged(): boolean {
      return this.hardwareChanged || this.notesChanged
    },
    nameChanged(): boolean {
      return !!this.saved && this.name.trim() !== this.saved.name
    },
    dirty(): boolean {
      return this.configChanged || this.nameChanged
    },
    /**
     * Why disks can't be added, removed or resized now (they change files at once, so the
     * VM must be stopped and the draft saved first); '' when they can.
     */
    diskChangesBlocked(): string {
      if (this.locked) return 'Shut the VM down to change its disks.'
      if (this.dirty) return 'Save or revert your changes first.'
      return ''
    },
    /** Notes can be saved any time; everything else only while the VM is stopped. */
    canSave(): boolean {
      if (!this.dirty || this.saving) return false
      return !this.locked || (!this.hardwareChanged && !this.nameChanged)
    },
  },
  actions: {
    /** Starts editing VM `id`: loads the library if needed and takes its config. */
    async open(id: string) {
      this.vmId = id
      const vms = useVmsStore()
      await vms.ensureLoaded()
      this.revert()
    },
    /** Drops the changes: the draft becomes the saved config again. */
    revert() {
      const config = this.vmId ? useVmsStore().entryOf(this.vmId)?.config : null
      this.saved = config ? copy(config) : null
      this.draft = config ? copy(config) : null
      this.name = config?.name ?? ''
      this.error = null
    },
    /**
     * The library changed elsewhere (e.g. the main window attached an ISO): take the new
     * config when nothing is being edited here.
     */
    refresh() {
      if (!this.dirty && !this.saving) this.revert()
    },
    /** Runs a disk change that acts at once, then takes the new config. */
    async changeDisks(run: (vms: ReturnType<typeof useVmsStore>, id: string) => Promise<unknown>) {
      if (!this.vmId || this.diskChangesBlocked || this.saving) return false
      this.saving = true
      this.error = null
      try {
        await run(useVmsStore(), this.vmId)
        return true
      } catch (error) {
        this.error = toApiError(error).message
        return false
      } finally {
        this.saving = false
        this.revert()
      }
    },
    addDisk(iface: DriveInterface, sizeGib: number) {
      return this.changeDisks((vms, id) => vms.addDisk(id, iface, sizeGib))
    },
    removeDrive(driveId: string) {
      return this.changeDisks((vms, id) => vms.removeDrive(id, driveId))
    },
    resizeDisk(driveId: string, sizeGib: number) {
      return this.changeDisks((vms, id) => vms.resizeDisk(id, driveId, sizeGib))
    },
    /** Moves drive `from` to position `to` (the boot order follows the drive order). */
    moveDrive(from: number, to: number) {
      const drives = this.draft?.drives
      if (!drives || from === to || to < 0 || to >= drives.length) return
      const [drive] = drives.splice(from, 1)
      if (drive) drives.splice(to, 0, drive)
    },
    /** Adds an empty CD drive (or with `iso`): SATA on x86, USB on ARM. */
    addCdrom(iso: string | null = null) {
      const d = this.draft
      if (!d) return
      let n = 0
      while (d.drives.some((x) => x.id === `cd${n}`)) n++
      d.drives.push({
        id: `cd${n}`,
        kind: 'cdrom',
        interface: d.arch === 'x86_64' ? 'sata' : 'usb',
        path: iso,
        read_only: true,
        removable: true,
      })
    },
    /** Removes a CD drive from the draft (disks go through `removeDrive`). */
    removeCdrom(driveId: string) {
      const d = this.draft
      if (d) d.drives = d.drives.filter((x) => !(x.id === driveId && x.kind === 'cdrom'))
    },
    /** Saves the settings, then the name. Returns whether everything was saved. */
    async save(): Promise<boolean> {
      if (!this.draft || !this.vmId || !this.canSave) return false
      const name = this.name.trim()
      if (!name) {
        this.tab = 'general'
        this.error = 'The name must not be empty.'
        return false
      }
      const vms = useVmsStore()
      const id = this.vmId
      this.saving = true
      this.error = null
      try {
        // Settings first (they are validated), then the name, which renames the folder.
        // While the VM runs only the notes can change: they are saved on their own.
        if (this.hardwareChanged) await vms.update(this.draft)
        else if (this.notesChanged) await vms.saveNotes(id, this.draft.notes)
        if (this.nameChanged) await vms.rename(id, name)
        this.saving = false
        this.revert()
        return true
      } catch (error) {
        this.error = toApiError(error).message
        this.saving = false
        return false
      }
    },
  },
})
