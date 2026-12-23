// VM actions as the UI triggers them: the vms store call plus the user feedback (toasts).
import { open } from '@tauri-apps/plugin-dialog'
import type { DriveInterface, ShutdownOutcome } from './bindings'
import { attempt } from './notify'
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
