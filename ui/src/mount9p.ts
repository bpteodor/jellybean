// How a guest mounts a shared folder (virtio-9p, see M6.3.1): the exact commands for its tag.
import type { OsKind } from './bindings'

/** Mount options: the virtio transport, the Linux 9p dialect and large messages (fast). */
const OPTIONS = 'trans=virtio,version=9p2000.L,msize=524288'

/** Where the guest mounts the folder: `/mnt/<tag>`. */
export const mountPoint = (tag: string) => `/mnt/${tag}`

/** The shell line that mounts the share now (Linux guests). */
export function mountCommand(tag: string, readOnly: boolean): string {
  const opts = readOnly ? `${OPTIONS},ro` : OPTIONS
  return `sudo mkdir -p ${mountPoint(tag)} && sudo mount -t 9p -o ${opts} ${tag} ${mountPoint(tag)}`
}

/** The `/etc/fstab` line that mounts it on every boot (`nofail`: boots without it too). */
export function fstabLine(tag: string, readOnly: boolean): string {
  const opts = `${OPTIONS},nofail${readOnly ? ',ro' : ''}`
  return `${tag} ${mountPoint(tag)} 9p ${opts} 0 0`
}

/** What to tell the user about mounting in a guest of `os`. Null when there are commands. */
export function mountCaveat(os: OsKind): string | null {
  if (os === 'windows')
    return 'Windows has no driver for these shared folders (virtio-9p). Use a network share instead.'
  if (os === 'other')
    return 'The commands are for Linux. Other systems need a virtio-9p driver (FreeBSD: mount -t p9fs).'
  return null
}
