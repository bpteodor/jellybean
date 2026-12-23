import { describe, expect, it } from 'vitest'
import { brokenExternalMenuItems, vmMenuItems } from '../components/sidebar/vmMenu'

function enabled(state: Parameters<typeof vmMenuItems>[0]) {
  return vmMenuItems(state)
    .filter((i) => !i.separator && !i.disabled)
    .map((i) => i.id)
}

describe('vmMenuItems', () => {
  it('enables actions per state', () => {
    const whenStopped = [
      'start',
      'edit',
      'clone',
      'attachIso',
      'importDisk',
      'export',
      'finder',
      'delete',
    ]
    expect(enabled('stopped')).toEqual(whenStopped)
    expect(enabled('crashed')).toEqual(whenStopped)
    expect(enabled('running')).toEqual(['stop', 'pause', 'console', 'finder'])
    expect(enabled('paused')).toEqual(['stop', 'resume', 'console', 'finder'])
    expect(enabled('starting')).toEqual(['console', 'finder'])
    expect(enabled('stopping')).toEqual(['console', 'finder'])
  })

  it('always lists the full set', () => {
    const ids = vmMenuItems('stopped').map((i) => i.id)
    expect(ids).toEqual([
      'start',
      'stop',
      'pause',
      'console',
      'sep1',
      'edit',
      'clone',
      'attachIso',
      'importDisk',
      'export',
      'finder',
      'sep2',
      'delete',
    ])
    expect(vmMenuItems('paused').map((i) => i.id)).toContain('resume')
  })

  it('removes external VMs instead of trashing them', () => {
    const ids = vmMenuItems('stopped', true).map((i) => i.id)
    expect(ids).toContain('forget')
    expect(ids).not.toContain('delete')
    expect(brokenExternalMenuItems().map((i) => i.id)).toEqual(['forget'])
  })
})
