import type { HostInfo_Serialize } from '../../bindings'
import { setupItems } from './setupChecks'

export type EmptyKind = 'no-qemu' | 'old-qemu' | 'no-firmware' | 'no-vms'

/**
 * Which empty state the main pane shows, or null when there is something to show.
 * Missing setup wins over an empty library (nothing could run anyway).
 */
export function emptyKind(host: HostInfo_Serialize | null, vmCount: number): EmptyKind | null {
  if (host) {
    const [qemu, firmware] = setupItems(host)
    if (qemu?.status === 'missing') return 'no-qemu'
    if (qemu?.status === 'old') return 'old-qemu'
    if (firmware?.status === 'missing') return 'no-firmware'
  }
  if (vmCount === 0) return 'no-vms'
  return null
}
