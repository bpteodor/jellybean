// VM actions as the UI triggers them: the vms store call plus the user feedback (toasts).
import { open, save } from '@tauri-apps/plugin-dialog'
import { call } from './api'
import { commands } from './bindings'
import type { DriveInterface, ImportedVm, ShutdownOutcome } from './bindings'
import { attempt } from './notify'
import { useNetworkStore } from './stores/network'
import { newOpId, useOpsStore } from './stores/ops'
import { useToastsStore } from './stores/toasts'
import { useVmsStore, type VmConfig } from './stores/vms'

/** File types offered by "Attach ISO…". */
export const ISO_FILTERS = [
  { name: 'Disc images', extensions: ['iso', 'img'] },
  { name: 'All files', extensions: ['*'] },
]
/** File types offered by "Import Disk…" (anything qemu-img can read). */
export const DISK_FILTERS = [
  { name: 'Disk images', extensions: ['qcow2', 'img', 'raw', 'vmdk', 'vdi', 'vhd', 'vhdx'] },
  { name: 'All files', extensions: ['*'] },
]

export type RunAction = 'start' | 'stop' | 'pause' | 'resume' | 'reset' | 'forceStop'

const VERB: Record<RunAction, string> = {
  start: 'start',
  stop: 'shut down',
  pause: 'pause',
  resume: 'resume',
  reset: 'reset',
  forceStop: 'force stop',
}

/**
 * Runs `action` on the VM; a failure shows a toast. A shutdown the guest ignores shows a warning
 * and resolves to `'timed_out'`; other actions resolve to `undefined`.
 */
export async function runVmAction(
  action: RunAction,
  id: string,
  name: string,
): Promise<ShutdownOutcome | undefined> {
  const store = useVmsStore()
  if (action === 'start') {
    // A Shared or Bridged card whose network isn't set up: offer to set it up first.
    const nets = store.entryOf(id)?.config?.networks ?? []
    if (!(await useNetworkStore().ensureFor(name, nets))) return undefined
  }
  const outcome = await attempt(`Could not ${VERB[action]} ${name}`, async () => {
    if (action === 'stop') return await store.stop(id)
    await store[action](id)
    return undefined
  })
  if (outcome === 'timed_out') {
    useToastsStore().push({
      kind: 'warning',
      title: `${name} did not shut down`,
      message: 'The guest ignored the request. Force stop ends it at once.',
    })
  }
  return outcome
}

/** Asks for an ISO and puts it in the VM's CD drive (adding one if needed). True if attached. */
export async function chooseAndAttachIso(config: VmConfig): Promise<boolean> {
  const iso = await open({ multiple: false, directory: false, filters: ISO_FILTERS })
  if (typeof iso !== 'string') return false
  const done = await attempt(`Could not attach the ISO to ${config.name}`, async () => {
    await useVmsStore().attachIso(config, iso)
    return true
  })
  if (done) {
    useToastsStore().push({
      kind: 'success',
      title: `Attached ${iso.split(/[\\/]/).pop()}`,
      message: `${config.name} boots from it next time it starts.`,
    })
  }
  return done ?? false
}

const fileName = (path: string) => path.split(/[\\/]/).pop() ?? path

/**
 * Asks for a disc image and puts it in CD drive `driveId` of the VM (a running guest gets it at
 * once). True if inserted.
 */
export async function chooseAndInsertMedia(
  id: string,
  name: string,
  driveId: string,
): Promise<boolean> {
  const iso = await open({ multiple: false, directory: false, filters: ISO_FILTERS })
  if (typeof iso !== 'string') return false
  const done = await attempt(`Could not insert ${fileName(iso)}`, async () => {
    await useVmsStore().insertMedia(id, driveId, iso)
    return true
  })
  if (done) {
    useToastsStore().push({ kind: 'success', title: `Inserted ${fileName(iso)}`, message: name })
  }
  return done ?? false
}

/** Ejects the disc in CD drive `driveId` of the VM. True if ejected. */
export async function ejectMedia(id: string, name: string, driveId: string): Promise<boolean> {
  const done = await attempt(`Could not eject the disc of ${name}`, async () => {
    await useVmsStore().ejectMedia(id, driveId)
    return true
  })
  return done ?? false
}

/**
 * Asks for a disk image and imports it into the VM as a new qcow2 disk (same interface as its
 * first disk, else VirtIO). Progress shows in the ops store. True if imported.
 */
export async function chooseAndImportDisk(config: VmConfig): Promise<boolean> {
  const source = await open({ multiple: false, directory: false, filters: DISK_FILTERS })
  if (typeof source !== 'string') return false
  const iface: DriveInterface = config.drives.find((d) => d.kind === 'disk')?.interface ?? 'virtio'
  const opId = newOpId()
  const done = await attempt(`Could not import the disk into ${config.name}`, async () => {
    await useVmsStore().importDisk(config.id, source, iface, opId)
    return true
  })
  useOpsStore().remove(opId)
  if (done) {
    useToastsStore().push({ kind: 'success', title: `Imported ${source.split(/[\\/]/).pop()}` })
  }
  return done ?? false
}

/** File type of exported VMs. */
export const ARCHIVE_FILTERS = [{ name: 'Jellybean VM', extensions: ['zst'] }]
/** What an exported VM's file name ends with. */
export const ARCHIVE_SUFFIX = '.jellybean.tar.zst'

/**
 * Asks where to save the stopped VM and exports it there as one `.jellybean.tar.zst` file.
 * Progress shows in the ops store. True if exported.
 */
export async function chooseAndExport(id: string, name: string): Promise<boolean> {
  const suggested = await attempt(`Could not export ${name}`, () => call(commands.exportName, id))
  if (!suggested) return false
  const picked = await save({ defaultPath: suggested, filters: ARCHIVE_FILTERS })
  if (typeof picked !== 'string') return false
  // The save panel may keep only the last extension.
  const dest = picked.endsWith(ARCHIVE_SUFFIX)
    ? picked
    : picked.replace(/(\.jellybean)?(\.tar)?(\.zst)?$/, '') + ARCHIVE_SUFFIX
  const opId = newOpId()
  const done = await attempt(`Could not export ${name}`, async () => {
    await useVmsStore().exportVm(id, name, dest, opId)
    return true
  })
  useOpsStore().remove(opId)
  if (done) {
    useToastsStore().push({
      kind: 'success',
      title: `Exported ${name}`,
      message: fileName(dest),
    })
  }
  return done ?? false
}

/**
 * Asks for an exported VM (`.jellybean.tar.zst`) and imports it into the library. Progress shows
 * in the ops store. Resolves to the new VM's id, or null.
 */
export async function chooseAndImportVm(): Promise<string | null> {
  const archive = await open({ multiple: false, directory: false, filters: ARCHIVE_FILTERS })
  if (typeof archive !== 'string') return null
  const opId = newOpId()
  const imported: ImportedVm | undefined = await attempt(
    `Could not import ${fileName(archive)}`,
    () => useVmsStore().importVm(archive, opId),
  )
  useOpsStore().remove(opId)
  const config = imported?.entry.config
  if (!imported || !config) return null
  useToastsStore().push({
    kind: 'success',
    title: `Imported ${config.name}`,
    message: imported.renewed
      ? 'This library already had that VM, so the copy got its own identity and MAC address.'
      : '',
  })
  return config.id
}

/**
 * Asks for a `.jellybean` folder outside the library and adds it to Jellybean, where it stays.
 * Resolves to the VM's id, or null.
 */
export async function chooseAndAddExisting(): Promise<string | null> {
  const dir = await open({ multiple: false, directory: true, title: 'Add an existing VM' })
  if (typeof dir !== 'string') return null
  const entry = await attempt(`Could not add ${fileName(dir)}`, () =>
    useVmsStore().addExisting(dir),
  )
  const config = entry?.config
  if (!config) return null
  useToastsStore().push({
    kind: 'success',
    title: `Added ${config.name}`,
    message: 'It stays in its folder; Jellybean keeps a reference to it.',
  })
  return config.id
}
