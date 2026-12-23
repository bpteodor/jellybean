import type { Arch, OsKind } from '../../bindings'
import type { DotState } from '../ui/MStatusDot.vue'
import { OS_ICON_LABEL, osIconName } from '../art/osIcons'

export interface VmRow {
  key: string
  id: string | null
  name: string
  arch: Arch
  os: OsKind
  icon: string | null
  state: DotState
  error: string | null
  /** ISO time of the last start, if known. */
  lastUsed: string | null
  /** CPU use in percent of the VM's cores, while it runs and was sampled. */
  cpu?: number | null
  /** The bundle folder. */
  path?: string
  /** Added from outside the library: removing it only forgets it. */
  external?: boolean
}

export type VmSort = 'name' | 'lastUsed' | 'status'

export const SORT_LABELS: Record<VmSort, string> = {
  name: 'Name',
  lastUsed: 'Last used',
  status: 'Status',
}

const STATUS_RANK: Record<DotState, number> = {
  running: 0,
  starting: 1,
  paused: 2,
  stopping: 3,
  crashed: 4,
  stopped: 5,
}

const ARCH_WORDS: Record<Arch, string> = {
  aarch64: 'arm arm64 aarch64',
  x86_64: 'x86 x86_64 x64 amd64 intel',
}

/** Text a row matches against: name, OS (family and mark) and architecture aliases. */
function haystack(row: VmRow): string {
  const mark = OS_ICON_LABEL[osIconName(row.os, row.icon)]
  return `${row.name} ${row.os} ${mark} ${row.error ? '' : ARCH_WORDS[row.arch]}`.toLowerCase()
}

/** Every whitespace-separated word of `query` must appear (case-insensitive). */
export function matches(row: VmRow, query: string): boolean {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean)
  if (words.length === 0) return true
  const text = haystack(row)
  return words.every((w) => text.includes(w))
}

const byName = (a: VmRow, b: VmRow) =>
  a.name.localeCompare(b.name, undefined, { sensitivity: 'base', numeric: true })

/** Filters by `query` and sorts. Name breaks ties; never-used VMs go last under Last used. */
export function filterAndSort(rows: VmRow[], query: string, sort: VmSort): VmRow[] {
  const out = rows.filter((r) => matches(r, query))
  out.sort((a, b) => {
    if (sort === 'status') {
      const d = STATUS_RANK[a.state] - STATUS_RANK[b.state]
      if (d !== 0) return d
    } else if (sort === 'lastUsed') {
      if (a.lastUsed !== b.lastUsed) {
        if (a.lastUsed === null) return 1
        if (b.lastUsed === null) return -1
        return a.lastUsed < b.lastUsed ? 1 : -1
      }
    }
    return byName(a, b)
  })
  return out
}
