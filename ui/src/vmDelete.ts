import type { DriveStatus_Serialize, VmEntry_Serialize } from './bindings'
import { formatBytes } from './format'

/** The VMs (other than `target`) with a disk whose backing file is inside `target`'s bundle. */
export function linkedClonesOf(
  target: VmEntry_Serialize,
  all: VmEntry_Serialize[],
  drives: Record<string, DriveStatus_Serialize[]>,
): string[] {
  const folder = `${target.path.replace(/\/+$/, '')}/`
  const bundleName = `/${folder.split('/').filter(Boolean).pop()}/`
  return all
    .filter((vm) => vm.config && vm.path !== target.path)
    .filter((vm) =>
      (drives[vm.config!.id] ?? []).some((d) => {
        const backing = d.info?.backing_file
        return !!backing && (backing.startsWith(folder) || backing.includes(bundleName))
      }),
    )
    .map((vm) => vm.config!.name)
}

/** What "Move to Trash" does to `target`, in a few sentences. */
export function deleteMessage(
  target: VmEntry_Serialize,
  all: VmEntry_Serialize[],
  drives: Record<string, DriveStatus_Serialize[]>,
): string {
  const id = target.config?.id
  const own = (id ? drives[id] : undefined) ?? []
  const inside = own.filter((d) => d.kind === 'disk' && d.path?.startsWith(target.path))
  const used = inside.reduce((sum, d) => sum + (d.info?.actual_size ?? 0), 0)
  const parts = [
    inside.length
      ? `Its folder with ${inside.length === 1 ? 'its disk' : `${inside.length} disks`}${
          used ? ` (${formatBytes(used)} on this Mac)` : ''
        } goes to the Trash; you can put it back from there.`
      : 'Its folder goes to the Trash; you can put it back from there.',
  ]
  if (own.some((d) => d.kind === 'cdrom' && d.path))
    parts.push('ISOs elsewhere stay where they are.')
  const clones = linkedClonesOf(target, all, drives)
  if (clones.length) {
    parts.push(
      `Linked ${clones.length === 1 ? 'clone' : 'clones'} ${clones.map((n) => `“${n}”`).join(', ')} ${
        clones.length === 1 ? 'reads' : 'read'
      } from its disks and will stop working.`,
    )
  }
  return parts.join(' ')
}
