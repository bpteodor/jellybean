import { defineStore } from 'pinia'
import { call, toApiError, type ApiError } from '../api'
import { useOpsStore } from './ops'
import {
  commands,
  type DriveInterface,
  type DriveStatus_Serialize,
  type NewDiskSpec,
  type VmConfig_Serialize,
  type VmEntry_Serialize,
} from '../bindings'

export type VmEntry = VmEntry_Serialize
export type VmConfig = VmConfig_Serialize
export type DriveStatus = DriveStatus_Serialize

let firstLoad: Promise<void> | null = null

export const useLibraryStore = defineStore('library', {
  state: () => ({
    vms: [] as VmEntry[],
    /** Drive images per VM id, filled after each refresh. */
    drives: {} as Record<string, DriveStatus[]>,
    loading: false,
    /** True after the first refresh finished (successfully or not). */
    loaded: false,
    error: null as ApiError | null,
  }),
  getters: {
    /** Total virtual size of a VM's disk images in bytes, or null if unknown. */
    diskBytes(state) {
      return (id: string): number | null => {
        const list = state.drives[id]
        if (!list) return null
        const disks = list.filter((d) => d.kind === 'disk' && d.info)
        return disks.length ? disks.reduce((sum, d) => sum + (d.info?.virtual_size ?? 0), 0) : null
      }
    },
  },
  actions: {
    /** Loads the list once; later calls share the first load. */
    ensureLoaded(): Promise<void> {
      if (this.loaded) return Promise.resolve()
      firstLoad ??= this.refresh().finally(() => (firstLoad = null))
      return firstLoad
    },
    /** Reloads the VM list, then the drive sizes of each readable VM. */
    async refresh() {
      this.loading = true
      this.error = null
      try {
        this.vms = await call(commands.listVms)
        await Promise.all(
          this.vms.map(async (vm) => {
            if (!vm.config) return
            const id = vm.config.id
            try {
              this.drives[id] = await call(commands.vmDrives, id)
            } catch {
              delete this.drives[id]
            }
          }),
        )
      } catch (error) {
        this.error = toApiError(error)
      } finally {
        this.loading = false
        this.loaded = true
      }
    },
    /** Records that a VM just started (for "Last used" sorting without a reload). */
    touch(id: string, when = new Date()) {
      const entry = this.vms.find((v) => v.config?.id === id)
      if (entry) entry.last_used = when.toISOString().replace(/\.\d{3}Z$/, 'Z')
    },
    /** Replaces (or adds) one entry after a change. */
    upsert(entry: VmEntry) {
      const id = entry.config?.id
      const i = this.vms.findIndex((v) => v.config?.id === id)
      if (i >= 0) this.vms[i] = entry
      else this.vms.push(entry)
    },
    async create(config: VmConfig, newDisk: NewDiskSpec | null): Promise<VmEntry> {
      const entry = await call(commands.createVm, config, newDisk)
      await this.refresh()
      return entry
    },
    async update(config: VmConfig): Promise<VmEntry> {
      const entry = await call(commands.updateVm, config)
      this.upsert(entry)
      return entry
    },
    /** Saves the VM's notes (allowed while it runs). */
    async saveNotes(id: string, notes: string): Promise<VmEntry> {
      const entry = await call(commands.setVmNotes, id, notes)
      this.upsert(entry)
      return entry
    },
    async rename(id: string, name: string): Promise<VmEntry> {
      await call(commands.renameVm, id, name)
      await this.refresh()
      return this.vms.find((v) => v.config?.id === id) as VmEntry
    },
    async remove(id: string) {
      await call(commands.deleteVm, id)
      this.vms = this.vms.filter((v) => v.config?.id !== id)
      delete this.drives[id]
    },
    /**
     * Imports a disk image into the VM, tracked as operation `opId` in the ops store
     * (which receives the backend's `op-progress` events).
     */
    async importDisk(id: string, source: string, iface: DriveInterface, opId: string) {
      const ops = useOpsStore()
      ops.start(`Importing ${source.split(/[\\/]/).pop()}`, opId)
      try {
        const entry = await call(commands.importDisk, opId, id, source, iface)
        ops.finish(opId)
        this.upsert(entry)
        this.drives[id] = await call(commands.vmDrives, id)
      } catch (error) {
        const apiError = toApiError(error)
        ops.fail(opId, apiError.message)
        throw apiError
      }
    },
    /**
     * Puts `iso` in the VM's first CD drive, adding a drive when it has none
     * (SATA on x86_64, USB on ARM).
     */
    async attachIso(config: VmConfig, iso: string): Promise<VmEntry> {
      const drives = config.drives.map((d) => ({ ...d }))
      const cd = drives.find((d) => d.kind === 'cdrom')
      if (cd) cd.path = iso
      else {
        let n = 0
        while (drives.some((d) => d.id === `cd${n}`)) n++
        drives.push({
          id: `cd${n}`,
          kind: 'cdrom',
          interface: config.arch === 'x86_64' ? 'sata' : 'usb',
          path: iso,
          read_only: true,
          removable: true,
        })
      }
      return await this.update({ ...config, drives })
    },
    async showInFinder(id: string) {
      await call(commands.showVmInFinder, id)
    },
  },
})
