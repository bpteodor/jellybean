import { describe, expect, it } from 'vitest'
import { filterAndSort, matches, type VmRow } from '../components/sidebar/vmListModel'

function row(name: string, over: Partial<VmRow> = {}): VmRow {
  return {
    key: name,
    id: name,
    name,
    arch: 'x86_64',
    os: 'linux',
    icon: null,
    state: 'stopped',
    error: null,
    lastUsed: null,
    ...over,
  }
}

const rows = [
  row('debian', { lastUsed: '2026-12-20T10:00:00Z' }),
  row('Alpine', { arch: 'aarch64', state: 'running', lastUsed: '2026-12-22T09:00:00Z' }),
  row('Win11', { os: 'windows', arch: 'aarch64', state: 'paused' }),
  row('FreeBSD', { os: 'other', icon: 'bsd', state: 'crashed' }),
  row('vm10'),
  row('vm9'),
]

describe('vm list search', () => {
  it('matches name, OS and architecture aliases, all words required', () => {
    const names = (q: string) => rows.filter((r) => matches(r, q)).map((r) => r.name)
    expect(names('alp')).toEqual(['Alpine'])
    expect(names('ARM')).toEqual(['Alpine', 'Win11'])
    expect(names('aarch64 windows')).toEqual(['Win11'])
    expect(names('bsd')).toEqual(['FreeBSD'])
    expect(names('amd64 linux')).toEqual(['debian', 'vm10', 'vm9'])
    expect(names('  ')).toHaveLength(6)
    expect(names('nothing')).toEqual([])
  })
})

describe('vm list sort', () => {
  const names = (sort: 'name' | 'lastUsed' | 'status') =>
    filterAndSort(rows, '', sort).map((r) => r.name)

  it('sorts by name case-insensitively and numerically', () => {
    expect(names('name')).toEqual(['Alpine', 'debian', 'FreeBSD', 'vm9', 'vm10', 'Win11'])
  })

  it('sorts by last used, newest first, never-used last by name', () => {
    expect(names('lastUsed')).toEqual(['Alpine', 'debian', 'FreeBSD', 'vm9', 'vm10', 'Win11'])
    const swapped = filterAndSort(
      [
        row('b', { lastUsed: '2026-01-01T00:00:00Z' }),
        row('a'),
        row('c', { lastUsed: '2026-06-01T00:00:00Z' }),
      ],
      '',
      'lastUsed',
    )
    expect(swapped.map((r) => r.name)).toEqual(['c', 'b', 'a'])
  })

  it('sorts by status: running, paused, crashed, stopped', () => {
    expect(names('status')).toEqual(['Alpine', 'Win11', 'FreeBSD', 'debian', 'vm9', 'vm10'])
  })

  it('does not mutate its input', () => {
    const copy = [...rows]
    filterAndSort(rows, '', 'status')
    expect(rows).toEqual(copy)
  })
})
