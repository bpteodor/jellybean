import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'

const listen = vi.hoisted(() => vi.fn())
const commands = vi.hoisted(() => ({
  getVmStates: vi.fn(),
  listVms: vi.fn(),
  vmDrives: vi.fn(),
  deleteVm: vi.fn(),
  hostInfo: vi.fn(),
  shutdownVm: vi.fn(),
}))
vi.mock('../bindings', () => ({ commands, events: { vmState: { listen } } }))

import { isActive, useVmsStore } from '../stores/vms'

function entry(id: string, name: string) {
  return { path: `/l/${id}`, folder_name: name, error: null, last_used: null, config: { id, name } }
}

describe('vms store', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    vi.clearAllMocks()
  })

  it('subscribes once, loads states and follows vm-state events', async () => {
    let handler: ((e: { payload: unknown }) => void) | undefined
    listen.mockImplementation(async (h) => {
      handler = h
      return () => {}
    })
    commands.getVmStates.mockResolvedValue([{ id: 'a', state: { state: 'running' }, accel: null }])
    const store = useVmsStore()
    expect(store.runOf('a').state.state).toBe('stopped')
    await Promise.all([store.subscribe(), store.subscribe()])
    await store.subscribe()
    expect(listen).toHaveBeenCalledTimes(1)
    expect(store.runOf('a').state.state).toBe('running')
    handler?.({ payload: { id: 'a', state: { state: 'paused' }, accel: null } })
    expect(store.runOf('a').state.state).toBe('paused')
  })

  it('loads the library with drives and tracks the selected VM', async () => {
    commands.listVms.mockResolvedValue([entry('a', 'A'), entry('b', 'B')])
    commands.vmDrives.mockImplementation(async (id: string) => {
      if (id === 'b') throw { kind: 'NotFound', message: 'gone' }
      return [{ drive_id: 'd', kind: 'disk', path: '/x', error: null, info: { virtual_size: 10 } }]
    })
    const store = useVmsStore()
    await store.ensureLoaded()
    expect(store.loaded).toBe(true)
    expect(store.diskBytes('a')).toBe(10)
    expect(store.diskBytes('b')).toBeNull()
    store.setSelected('b')
    expect(store.selected?.config?.name).toBe('B')

    commands.deleteVm.mockResolvedValue(null)
    store.applyState({
      id: 'b',
      state: { state: 'crashed', code: 1, last_log_lines: [] },
      accel: null,
    })
    await store.remove('b')
    expect(store.vms.map((v) => v.config?.id)).toEqual(['a'])
    expect(store.selectedId).toBeNull()
    expect(store.states.b).toBeUndefined()
  })

  it('stamps last_used when a VM starts', () => {
    const store = useVmsStore()
    store.vms = [entry('a', 'A')] as never
    store.applyState({ id: 'a', state: { state: 'starting' }, accel: null })
    expect(store.vms[0]!.last_used).toMatch(/^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ$/)
  })

  it('detects the host once and keeps errors', async () => {
    commands.hostInfo.mockRejectedValueOnce({ kind: 'Qemu', message: 'boom' })
    const store = useVmsStore()
    await Promise.all([store.ensureHost(), store.ensureHost()])
    expect(commands.hostInfo).toHaveBeenCalledTimes(1)
    expect(store.hostError?.message).toBe('boom')
    commands.hostInfo.mockResolvedValue({ version: { major: 10, minor: 1, patch: 2 } })
    await store.ensureHost()
    expect(store.hostVersionLabel).toBe('10.1.2')
  })

  it('stop() asks for a shutdown and returns the outcome', async () => {
    commands.shutdownVm.mockResolvedValue('timed_out')
    expect(await useVmsStore().stop('a')).toBe('timed_out')
    expect(commands.shutdownVm).toHaveBeenCalledWith('a', null)
  })

  it('knows which states have a QEMU process', () => {
    expect(isActive('running')).toBe(true)
    expect(isActive('stopping')).toBe(true)
    expect(isActive('stopped')).toBe(false)
    expect(isActive('crashed')).toBe(false)
  })
})
