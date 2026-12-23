import { describe, expect, it } from 'vitest'
import { vmMenuItems } from '../components/sidebar/vmMenu'

function enabled(state: Parameters<typeof vmMenuItems>[0]) {
  return vmMenuItems(state)
    .filter((i) => !i.separator && !i.disabled)
    .map((i) => i.id)
}

describe('vmMenuItems', () => {
  it('enables actions per state', () => {
    const whenStopped = ['start', 'edit', 'attachIso', 'importDisk', 'finder', 'delete']
    expect(enabled('stopped')).toEqual(whenStopped)
    expect(enabled('crashed')).toEqual(whenStopped)
    expect(enabled('running')).toEqual(['stop', 'pause', 'finder'])
    expect(enabled('paused')).toEqual(['stop', 'resume', 'finder'])
    expect(enabled('starting')).toEqual(['finder'])
    expect(enabled('stopping')).toEqual(['finder'])
  })

  it('always lists the full set, Clone disabled until M4', () => {
    const ids = vmMenuItems('stopped').map((i) => i.id)
    expect(ids).toEqual([
      'start',
      'stop',
      'pause',
      'sep1',
      'edit',
      'clone',
      'attachIso',
      'importDisk',
      'finder',
      'sep2',
      'delete',
    ])
    expect(vmMenuItems('paused').map((i) => i.id)).toContain('resume')
  })
})
