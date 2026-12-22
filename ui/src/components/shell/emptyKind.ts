import type { HostInfo_Serialize } from '../../bindings'

export type EmptyKind = 'no-qemu' | 'old-qemu' | 'no-vms'

/**
 * Which empty state the main pane shows, or null when there is something to show.
 * A missing QEMU wins over an empty library (nothing could run anyway).
 */
export function emptyKind(host: HostInfo_Serialize | null, vmCount: number): EmptyKind | null {
  if (host && !host.qemu_found) return 'no-qemu'
  if (host && host.qemu_found && !host.version_supported && host.install_hint) return 'old-qemu'
  if (vmCount === 0) return 'no-vms'
  return null
}
