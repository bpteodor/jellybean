import type { VmSnapshot } from '../../bindings'
import { formatBytes } from '../../format'

/** Default name for a new snapshot: `Snapshot 2026-12-23 10.31`. */
export function defaultSnapshotName(at = new Date()): string {
  const p = (n: number) => String(n).padStart(2, '0')
  return `Snapshot ${at.getFullYear()}-${p(at.getMonth() + 1)}-${p(at.getDate())} ${p(at.getHours())}.${p(at.getMinutes())}`
}

/** A snapshot name the backend accepts, or the reason it doesn't (mirrors `check_name`). */
export function snapshotNameError(name: string, taken: string[]): string {
  const n = name.trim()
  if (!n) return 'Give the snapshot a name.'
  if ([...n].length > 64) return 'Use at most 64 characters.'
  if (/^\d+$/.test(n)) return 'Use at least one letter or symbol, not only digits.'
  if (/[\u0000-\u001f\u007f]/.test(n)) return 'Control characters are not allowed.'
  if (taken.includes(n)) return 'A snapshot with this name exists.'
  return ''
}

/** "23 Dec 2026, 10:31" in the user's locale. */
export function snapshotDate(s: VmSnapshot): string {
  if (s.date_sec == null) return ''
  return new Date(s.date_sec * 1000).toLocaleString(undefined, {
    dateStyle: 'medium',
    timeStyle: 'short',
  })
}

/** What the snapshot holds: "Disks + 512 MB memory" or "Disks only". */
export function snapshotContents(s: VmSnapshot): string {
  return s.has_state ? `Disks + ${formatBytes(s.vm_state_size)} memory` : 'Disks only'
}

/** Why Restore is off for this snapshot right now, or '' when it is allowed. */
export function restoreBlocked(s: VmSnapshot, running: boolean): string {
  if (!s.complete) return 'A disk was added after this snapshot, so it cannot be restored.'
  if (running && !s.has_state)
    return 'Taken while the VM was stopped: shut the VM down to restore it.'
  return ''
}
