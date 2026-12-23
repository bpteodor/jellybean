import { defineStore } from 'pinia'
import { call, toApiError, type ApiError } from '../api'
import {
  commands,
  events,
  type AccelChoice,
  type DriveInterface,
  type DriveStatus_Serialize,
  type HostInfo_Serialize,
  type MediaState_Serialize,
  type DiskSource,
  type ImportedVm,
  type ShutdownOutcome,
  type VmConfig_Serialize,
  type VmEntry_Serialize,
  type VmState_Serialize,
  type VmSerial,
  type VmStateChanged_Serialize,
} from '../bindings'
import { useStatsStore } from './stats'
import { useOpsStore } from './ops'
import { windowLabel } from '../platform'
import { appendCapped, cleanSerial } from '../serial'
import { cdDrives, type CdDrive } from '../media'

export type VmEntry = VmEntry_Serialize
export type VmConfig = VmConfig_Serialize
export type DriveStatus = DriveStatus_Serialize
export type HostInfo = HostInfo_Serialize
export type VmState = VmState_Serialize
export type RunState = VmState['state']

/** What the UI knows about one VM's run state. */
export interface VmRun {
  state: VmState
  accel: AccelChoice | null
}

const STOPPED: VmRun = { state: { state: 'stopped' }, accel: null }

/** True while a QEMU process exists for the VM. */
export function isActive(state: RunState): boolean {
  return state !== 'stopped' && state !== 'crashed'
}

/**
 * The drives of `config` with `iso` in its first CD drive, adding a drive when it has none
 * (SATA on x86_64, USB on ARM).
 */
export function drivesWithIso(config: VmConfig, iso: string): VmConfig['drives'] {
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
  return drives
}

/** The drives plus one more CD drive (`cdN`, the next free id) holding `iso`. */
export function drivesWithExtraCd(config: VmConfig, iso: string): VmConfig['drives'] {
  const drives = config.drives.map((d) => ({ ...d }))
  const existing = drives.find((d) => d.kind === 'cdrom')
  let n = 0
  while (drives.some((d) => d.id === `cd${n}`)) n++
  drives.push({
    id: `cd${n}`,
    kind: 'cdrom',
    interface: existing?.interface ?? (config.arch === 'x86_64' ? 'sata' : 'usb'),
    path: iso,
    read_only: true,
    removable: true,
  })
  return drives
}

/** Tells the other windows (main, settings) that the library changed. Best effort. */
function announceChange() {
  try {
    void events.libraryChanged.emit({ from: windowLabel() }).catch(() => {})
  } catch {
    // Not in Tauri (tests, browser preview): nobody to tell.
  }
}

let libraryLoad: Promise<void> | null = null
/** Unlisten functions of the active event subscription; null when not subscribed. */
let unlisteners: (() => void)[] | null = null
let hostLoad: Promise<void> | null = null

/**
 * Everything the main window shows about VMs: the library (`vms`, their `drives`), run states
 * kept current from backend events (`states`), the selected VM and the host detection result.
 * Every backend call for VMs goes through an action here.
 */
export const useVmsStore = defineStore('vms', {
  state: () => ({
    vms: [] as VmEntry[],
    /** Drive images per VM id, filled after each load. */
    drives: {} as Record<string, DriveStatus[]>,
    /** Run state per VM id (absent = stopped). */
    states: {} as Record<string, VmRun>,
    /** Serial output per VM id, filled while a serial view tails it (see `serial_tail`). */
    serial: {} as Record<string, string>,
    /** What is in the CD drives of each running VM, as QEMU reports it (see `vm-media`). */
    media: {} as Record<string, MediaState_Serialize[]>,
    /** Latest screen thumbnail per VM id (data URL), in windows that asked for them. */
    thumbs: {} as Record<string, string>,
    /** This window shows thumbnails: renewed ones are fetched (see `loadThumbs`). */
    thumbsWanted: false,
    /** The VM shown in the main pane (mirrors the `/vm/:id` route). */
    selectedId: null as string | null,
    hostInfo: null as HostInfo | null,
    loading: false,
    /** True after the first library load finished (successfully or not). */
    loaded: false,
    error: null as ApiError | null,
    hostLoading: false,
    hostError: null as ApiError | null,
  }),
  getters: {
    /** The VM's run state (Stopped when the backend never reported one). */
    runOf(state) {
      return (id: string): VmRun => state.states[id] ?? STOPPED
    },
    entryOf(state) {
      return (id: string): VmEntry | undefined => state.vms.find((v) => v.config?.id === id)
    },
    /** The VM's CD drives, with what is in them now while it runs. */
    cdDrivesOf(state) {
      return (id: string): CdDrive[] => {
        const config = state.vms.find((v) => v.config?.id === id)?.config
        return config ? cdDrives(config, state.media[id]) : []
      }
    },
    selected(state): VmEntry | null {
      const id = state.selectedId
      return id ? (state.vms.find((v) => v.config?.id === id) ?? null) : null
    },
    /** Total virtual size of a VM's disk images in bytes, or null if unknown. */
    diskBytes(state) {
      return (id: string): number | null => {
        const list = state.drives[id]
        if (!list) return null
        const disks = list.filter((d) => d.kind === 'disk' && d.info)
        return disks.length ? disks.reduce((sum, d) => sum + (d.info?.virtual_size ?? 0), 0) : null
      }
    },
    hostVersionLabel(state): string {
      const v = state.hostInfo?.version
      return v ? `${v.major}.${v.minor}.${v.patch}` : ''
    },
  },
  actions: {
    // ---- library ----

    /** Reloads the VM list, then the drive sizes of each readable VM. */
    async load() {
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
    /** Loads the list once; later calls share the first load. */
    ensureLoaded(): Promise<void> {
      if (this.loaded) return Promise.resolve()
      libraryLoad ??= this.load().finally(() => (libraryLoad = null))
      return libraryLoad
    },
    /** Replaces (or adds) one entry after a change. */
    upsert(entry: VmEntry) {
      const id = entry.config?.id
      const i = this.vms.findIndex((v) => v.config?.id === id)
      if (i >= 0) this.vms[i] = entry
      else this.vms.push(entry)
    },
    /** Records that a VM just started (for "Last used" sorting without a reload). */
    touch(id: string, when = new Date()) {
      const entry = this.entryOf(id)
      if (entry) entry.last_used = when.toISOString().replace(/\.\d{3}Z$/, 'Z')
    },
    setSelected(id: string | null) {
      this.selectedId = id
    },
    /**
     * Creates a VM with its disk (new or imported), tracked as operation `opId` in the ops
     * store, then reloads the library.
     */
    async createFrom(config: VmConfig, disk: DiskSource, opId: string): Promise<VmEntry> {
      const ops = useOpsStore()
      ops.start(`Creating ${config.name}`, opId)
      try {
        const entry = await call(commands.createVmFrom, opId, config, disk)
        ops.finish(opId)
        await this.load()
        announceChange()
        return entry
      } catch (error) {
        const apiError = toApiError(error)
        ops.fail(opId, apiError.message)
        throw apiError
      }
    },
    /**
     * Clones a stopped VM (a full copy, or `linked` to the original's disks), tracked as
     * operation `opId` in the ops store, then reloads the library.
     */
    async cloneVm(id: string, name: string, linked: boolean, opId: string): Promise<VmEntry> {
      const ops = useOpsStore()
      ops.start(`Cloning as ${name}`, opId)
      try {
        const entry = await call(commands.cloneVm, opId, id, name, linked)
        ops.finish(opId)
        await this.load()
        announceChange()
        return entry
      } catch (error) {
        const apiError = toApiError(error)
        ops.fail(opId, apiError.message)
        throw apiError
      }
    },
    async update(config: VmConfig): Promise<VmEntry> {
      const entry = await call(commands.updateVm, config)
      this.upsert(entry)
      announceChange()
      return entry
    },
    /** Saves the VM's notes (allowed while it runs). */
    async saveNotes(id: string, notes: string): Promise<VmEntry> {
      const entry = await call(commands.setVmNotes, id, notes)
      this.upsert(entry)
      announceChange()
      return entry
    },
    async rename(id: string, name: string): Promise<VmEntry> {
      await call(commands.renameVm, id, name)
      await this.load()
      announceChange()
      return this.entryOf(id) as VmEntry
    },
    /** Moves the VM to the Trash. */
    /** Forgets the VM outside the library at `path` (its folder stays). */
    async forget(path: string) {
      await call(commands.forgetVm, path)
      announceChange()
      const id = this.vms.find((v) => v.path === path)?.config?.id
      this.vms = this.vms.filter((v) => v.path !== path)
      if (id) {
        delete this.drives[id]
        delete this.states[id]
        if (this.selectedId === id) this.selectedId = null
      }
    },
    /** Adds the VM folder at `path` (outside the library) to Jellybean. */
    async addExisting(path: string): Promise<VmEntry> {
      const entry = await call(commands.addExistingVm, path)
      this.upsert(entry)
      announceChange()
      const id = entry.config?.id
      if (id) {
        try {
          this.drives[id] = await call(commands.vmDrives, id)
        } catch {
          // Sizes are optional.
        }
      }
      return entry
    },
    async remove(id: string) {
      await call(commands.deleteVm, id)
      announceChange()
      this.vms = this.vms.filter((v) => v.config?.id !== id)
      delete this.drives[id]
      delete this.states[id]
      if (this.selectedId === id) this.selectedId = null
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
        announceChange()
        this.drives[id] = await call(commands.vmDrives, id)
      } catch (error) {
        const apiError = toApiError(error)
        ops.fail(opId, apiError.message)
        throw apiError
      }
    },
    /** Imports an exported VM; progress shows in the ops store. */
    async importVm(archive: string, opId: string): Promise<ImportedVm> {
      const ops = useOpsStore()
      ops.start(`Importing ${archive.split(/[\\/]/).pop()}`, opId)
      try {
        const imported = await call(commands.importVm, opId, archive)
        ops.finish(opId)
        this.upsert(imported.entry)
        announceChange()
        return imported
      } catch (error) {
        const apiError = toApiError(error)
        ops.fail(opId, apiError.message)
        throw apiError
      }
    },
    /** Exports the stopped VM to `dest`; progress shows in the ops store. */
    async exportVm(id: string, name: string, dest: string, opId: string) {
      const ops = useOpsStore()
      ops.start(`Exporting ${name}`, opId)
      try {
        await call(commands.exportVm, opId, id, dest)
        ops.finish(opId)
      } catch (error) {
        const apiError = toApiError(error)
        ops.fail(opId, apiError.message)
        throw apiError
      }
    },
    /** Disk changes that act at once (the VM must be stopped); refresh sizes after. */
    async changeDisks(id: string, change: () => Promise<VmEntry>): Promise<VmEntry> {
      const entry = await change()
      this.upsert(entry)
      announceChange()
      try {
        this.drives[id] = await call(commands.vmDrives, id)
      } catch {
        delete this.drives[id]
      }
      return entry
    },
    async addDisk(id: string, iface: DriveInterface, sizeGib: number): Promise<VmEntry> {
      return this.changeDisks(id, () => call(commands.addDisk, id, iface, sizeGib))
    },
    /** Removes a drive; a disk image inside the VM goes to the Trash. */
    async removeDrive(id: string, driveId: string): Promise<VmEntry> {
      return this.changeDisks(id, () => call(commands.removeDrive, id, driveId))
    },
    async resizeDisk(id: string, driveId: string, sizeGib: number): Promise<VmEntry> {
      return this.changeDisks(id, () => call(commands.resizeDisk, id, driveId, sizeGib))
    },
    /** Puts the disc image at `path` in CD drive `driveId`; a running guest gets it at once. */
    async insertMedia(id: string, driveId: string, path: string): Promise<VmEntry> {
      return this.changeDisks(id, () => call(commands.insertMedia, id, driveId, path))
    },
    /** Empties CD drive `driveId`, ejecting the disc from a running guest. */
    async ejectMedia(id: string, driveId: string): Promise<VmEntry> {
      return this.changeDisks(id, () => call(commands.ejectMedia, id, driveId))
    },
    /** Puts `iso` in the VM's first CD drive (see {@link drivesWithIso}) and saves. */
    async attachIso(config: VmConfig, iso: string): Promise<VmEntry> {
      return await this.update({ ...config, drives: drivesWithIso(config, iso) })
    },
    async showInFinder(id: string) {
      await call(commands.showVmInFinder, id)
    },
    async openLog(id: string) {
      await call(commands.openVmLog, id)
    },

    // ---- run state ----

    applyState(event: VmStateChanged_Serialize) {
      const before = this.states[event.id]?.state.state
      this.states[event.id] = { state: event.state, accel: event.accel ?? null }
      if (!isActive(event.state.state)) {
        delete this.media[event.id]
        useStatsStore().clear(event.id)
      }
      if (event.state.state === 'starting' && before !== 'starting') this.touch(event.id)
    },
    // ---- backend events ----

    /**
     * Listens to `vm-state` (run states), `vm-serial` (serial output) and `op-progress` (the ops
     * store), then loads the current run states. Idempotent; undo with `unsubscribe`.
     */
    async subscribe() {
      if (unlisteners) return
      const mine: (() => void)[] = []
      unlisteners = mine
      const ops = useOpsStore()
      const pending = [
        events.vmState.listen((e) => this.applyState(e.payload)),
        events.vmSerial.listen((e) => this.receiveSerial(e.payload)),
        events.opProgress.listen((e) => ops.progress(e.payload)),
        events.vmMedia.listen((e) => this.applyMedia(e.payload.id, e.payload.media)),
        events.vmThumbnail.listen((e) => {
          if (this.thumbsWanted) void this.loadThumb(e.payload.id)
        }),
        // Another window changed the library: reload it.
        events.libraryChanged.listen((e) => {
          if (e.payload.from !== windowLabel()) void this.load()
        }),
      ]
      for (const p of pending) {
        const unlisten = await p
        // Unsubscribed meanwhile: drop listeners as they arrive.
        if (typeof unlisten !== 'function') continue
        if (unlisteners === mine) mine.push(unlisten)
        else unlisten()
      }
      if (unlisteners === mine) await this.loadStates()
    },
    /** Stops listening to backend events. */
    unsubscribe() {
      const list = unlisteners
      unlisteners = null
      for (const unlisten of list ?? []) unlisten()
    },
    receiveSerial(event: VmSerial) {
      const before = event.reset ? '' : (this.serial[event.id] ?? '')
      this.serial[event.id] = appendCapped(before, cleanSerial(event.chunk))
    },
    clearSerial(id: string) {
      this.serial[id] = ''
    },
    dropSerial(id: string) {
      delete this.serial[id]
    },
    /** Fetches the VM's latest screen thumbnail (kept when there is none). */
    async loadThumb(id: string) {
      try {
        const url = await call(commands.vmThumbnail, id)
        if (url) this.thumbs[id] = url
      } catch {
        // No picture: the placeholder art stays.
      }
    },
    /** Shows thumbnails in this window: loads every VM's last one and follows renewals. */
    async loadThumbs() {
      this.thumbsWanted = true
      await this.ensureLoaded()
      await Promise.all(this.vms.flatMap((vm) => (vm.config ? [this.loadThumb(vm.config.id)] : [])))
    },
    /** Loads the current run states (after subscribing to `vm-state`), and the CD drives of
     * the VMs that run. */
    async loadStates() {
      const states = await call(commands.getVmStates)
      for (const s of states) this.applyState(s)
      await Promise.all(
        states.filter((s) => isActive(s.state.state)).map((s) => this.loadMedia(s.id)),
      )
    },
    /** Fetches what is in a running VM's CD drives. */
    async loadMedia(id: string) {
      try {
        this.applyMedia(id, await call(commands.vmMedia, id))
      } catch {
        // Unknown: the settings' discs show.
      }
    },
    applyMedia(id: string, media: MediaState_Serialize[]) {
      if (media.length) this.media[id] = media
      else delete this.media[id]
    },
    async start(id: string) {
      await call(commands.startVm, id)
    },
    /** Asks the guest to power off; `timed_out` means it is still running. */
    async stop(id: string): Promise<ShutdownOutcome> {
      return await call(commands.shutdownVm, id, null)
    },
    async pause(id: string) {
      await call(commands.pauseVm, id)
    },
    async resume(id: string) {
      await call(commands.resumeVm, id)
    },
    async reset(id: string) {
      await call(commands.resetVm, id)
    },
    async forceStop(id: string) {
      await call(commands.killVm, id)
    },

    // ---- host ----

    /** Runs host detection again (spawns QEMU a few times, so it takes a moment). */
    async loadHost() {
      this.hostLoading = true
      this.hostError = null
      try {
        this.hostInfo = await call(commands.hostInfo)
      } catch (error) {
        this.hostError = toApiError(error)
      } finally {
        this.hostLoading = false
      }
    },
    /** Detects the host once; later calls share it. */
    ensureHost(): Promise<void> {
      if (this.hostInfo) return Promise.resolve()
      hostLoad ??= this.loadHost().finally(() => (hostLoad = null))
      return hostLoad
    },
  },
})
