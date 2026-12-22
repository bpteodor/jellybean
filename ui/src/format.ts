import type { Arch, OsKind } from './bindings'

/** Human label for an architecture. */
export function archLabel(arch: Arch): string {
  return arch === 'aarch64' ? 'ARM (AArch64)' : 'x86_64'
}

/** Formats a size given in MiB, e.g. 16384 → "16 GB". */
export function formatMib(mib: number | null | undefined): string {
  if (mib === null || mib === undefined) return 'unknown'
  if (mib >= 1024 * 1024) return `${(mib / (1024 * 1024)).toFixed(1)} TB`
  if (mib >= 1024) return `${Math.round(mib / 1024)} GB`
  return `${mib} MB`
}

/** Formats a byte count, e.g. 2147483648 → "2 GB", 1610612736 → "1.5 GB". */
export function formatBytes(bytes: number | null | undefined): string {
  if (bytes === null || bytes === undefined) return 'unknown'
  const units = ['bytes', 'KB', 'MB', 'GB', 'TB']
  let value = bytes
  let unit = 0
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024
    unit++
  }
  const text = Number.isInteger(value) || unit === 0 ? String(value) : value.toFixed(1)
  return `${text.replace(/\.0$/, '')} ${units[unit]}`
}

/** Human label for a guest OS family. */
export function osLabel(os: OsKind): string {
  return { linux: 'Linux', windows: 'Windows', other: 'Other' }[os]
}

/** Copies text to the clipboard, with a fallback for webviews without the async API. */
export async function copyText(text: string): Promise<void> {
  if (navigator.clipboard?.writeText) {
    try {
      await navigator.clipboard.writeText(text)
      return
    } catch {
      // fall through to the legacy path
    }
  }
  const el = document.createElement('textarea')
  el.value = text
  el.setAttribute('readonly', '')
  el.style.position = 'fixed'
  el.style.opacity = '0'
  document.body.appendChild(el)
  el.select()
  document.execCommand('copy')
  el.remove()
}
