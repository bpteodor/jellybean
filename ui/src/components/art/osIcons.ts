import type { OsKind } from '../../bindings'

/** Built-in OS marks. A VM's `icon` field may name one of these. */
export const OS_ICONS = ['linux', 'windows', 'bsd', 'generic'] as const
export type OsIconName = (typeof OS_ICONS)[number]

const DEFAULT_FOR_OS: Record<OsKind, OsIconName> = {
  linux: 'linux',
  windows: 'windows',
  other: 'generic',
}

/** The mark to show: the VM's `icon` if it names a built-in one, else the default for its OS. */
export function osIconName(
  os: OsKind | string | null | undefined,
  icon?: string | null,
): OsIconName {
  if (icon && (OS_ICONS as readonly string[]).includes(icon)) return icon as OsIconName
  return DEFAULT_FOR_OS[os as OsKind] ?? 'generic'
}

export const OS_ICON_LABEL: Record<OsIconName, string> = {
  linux: 'Linux',
  windows: 'Windows',
  bsd: 'BSD',
  generic: 'Other OS',
}
