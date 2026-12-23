import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'

const listen = vi.hoisted(() => vi.fn())
const serialListen = vi.hoisted(() => vi.fn())
const opListen = vi.hoisted(() => vi.fn())
const library = vi.hoisted(() => ({ listen: vi.fn(), emit: vi.fn() }))
const commands = vi.hoisted(() => ({
  getVmStates: vi.fn(),
  listVms: vi.fn(),
  vmDrives: vi.fn(),
  deleteVm: vi.fn(),
  hostInfo: vi.fn(),
  shutdownVm: vi.fn(),
  updateVm: vi.fn(),
  vmMedia: vi.fn().mockResolvedValue([]),
}))
const thumbListen = vi.hoisted(() => vi.fn().mockResolvedValue(() => {}))
const mediaListen = vi.hoisted(() => vi.fn().mockResolvedValue(() => {}))
vi.mock('../bindings', () => ({
  commands,
  events: {
    vmState: { listen },
    vmSerial: { listen: serialListen },
    opProgress: { listen: opListen },
    libraryChanged: library,
    vmThumbnail: { listen: thumbListen },
    vmMedia: { listen: mediaListen },
  },
}))

import { isActive, useVmsStore } from '../stores/vms'
import { useOpsStore } from '../stores/ops'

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
    serialListen.mockResolvedValue(() => {})
    opListen.mockResolvedValue(() => {})
    commands.getVmStates.mockResolvedValue([{ id: 'a', state: { state: 'running' }, accel: null }])
    const store = useVmsStore()
    expect(store.runOf('a').state.state).toBe('stopped')
    await Promise.all([store.subscribe(), store.subscribe()])
    await store.subscribe()
    expect(listen).toHaveBeenCalledTimes(1)
    expect(store.runOf('a').state.state).toBe('running')
    handler?.({ payload: { id: 'a', state: { state: 'paused' }, accel: null } })
    expect(store.runOf('a').state.state).toBe('paused')
    store.unsubscribe()
  })

  it('keeps the live CD media of running VMs', async () => {
    type H = (e: { payload: unknown }) => void
    let onState: H | undefined
    let onMedia: H | undefined
    listen.mockImplementation(async (h: H) => ((onState = h), () => {}))
    mediaListen.mockImplementation(async (h: H) => ((onMedia = h), () => {}))
    serialListen.mockResolvedValue(() => {})
    opListen.mockResolvedValue(() => {})
    const iso = { drive_id: 'cd0', path: '/isos/live.iso', tray_open: false }
    commands.getVmStates.mockResolvedValue([
      { id: 'a', state: { state: 'running' }, accel: null },
      { id: 'b', state: { state: 'stopped' }, accel: null },
    ])
    commands.vmMedia.mockResolvedValueOnce([iso])
    const store = useVmsStore()
    store.vms = [
      {
        ...entry('a', 'A'),
        config: {
          id: 'a',
          name: 'A',
          drives: [
            { id: 'disk0', kind: 'disk', path: 'disks/disk0.qcow2' },
            { id: 'cd0', kind: 'cdrom', path: '/isos/old.iso' },
          ],
        },
      },
    ] as never
    await store.subscribe()
    expect(commands.vmMedia).toHaveBeenCalledTimes(1)
    expect(commands.vmMedia).toHaveBeenCalledWith('a')
    expect(store.cdDrivesOf('a')).toEqual([{ id: 'cd0', path: '/isos/live.iso', trayOpen: false }])
    onMedia?.({ payload: { id: 'a', media: [{ ...iso, path: null, tray_open: true }] } })
    expect(store.cdDrivesOf('a')).toEqual([{ id: 'cd0', path: null, trayOpen: true }])
    // Once it stops, the settings' disc shows again.
    onState?.({ payload: { id: 'a', state: { state: 'stopped' }, accel: null } })
    expect(store.cdDrivesOf('a')).toEqual([{ id: 'cd0', path: '/isos/old.iso', trayOpen: false }])
    expect(store.cdDrivesOf('zzz')).toEqual([])
    store.unsubscribe()
  })

  it('collects serial output, forwards op progress and unsubscribes everything', async () => {
    type H = (e: { payload: unknown }) => void
    const handlers: Record<string, H> = {}
    const unlisten = { state: vi.fn(), serial: vi.fn(), op: vi.fn() }
    listen.mockImplementation(async (h: H) => ((handlers.state = h), unlisten.state))
    serialListen.mockImplementation(async (h: H) => ((handlers.serial = h), unlisten.serial))
    opListen.mockImplementation(async (h: H) => ((handlers.op = h), unlisten.op))
    commands.getVmStates.mockResolvedValue([])
    const store = useVmsStore()
    await store.subscribe()

    handlers.serial!({ payload: { id: 'a', chunk: 'Boot\r\n\x1b[32mOK\x1b[0m', reset: false } })
    handlers.serial!({ payload: { id: 'a', chunk: '\nlogin: ', reset: false } })
    expect(store.serial.a).toBe('Boot\nOK\nlogin: ')
    handlers.serial!({ payload: { id: 'a', chunk: 'again', reset: true } })
    expect(store.serial.a).toBe('again')
    store.clearSerial('a')
    expect(store.serial.a).toBe('')

    const ops = useOpsStore()
    ops.start('Importing', 'op1')
    handlers.op!({ payload: { op_id: 'op1', percent: 40 } })
    expect(ops.ops.op1!.percent).toBe(40)

    store.unsubscribe()
    expect(unlisten.state).toHaveBeenCalled()
    expect(unlisten.serial).toHaveBeenCalled()
    expect(unlisten.op).toHaveBeenCalled()
    await store.subscribe()
    expect(listen).toHaveBeenCalledTimes(2)
    store.unsubscribe()
  })

  it('drops listeners that arrive after unsubscribe', async () => {
    let resolveState: (f: () => void) => void = () => {}
    listen.mockReturnValue(new Promise((r) => (resolveState = r)))
    const late = vi.fn()
    serialListen.mockResolvedValue(() => {})
    opListen.mockResolvedValue(() => {})
    const store = useVmsStore()
    const pending = store.subscribe()
    store.unsubscribe()
    resolveState(late)
    await pending
    expect(late).toHaveBeenCalled()
    expect(commands.getVmStates).not.toHaveBeenCalled()
  })

  it('tells other windows about changes and reloads on theirs', async () => {
    let handler: ((e: { payload: { from: string } }) => void) | undefined
    listen.mockResolvedValue(() => {})
    serialListen.mockResolvedValue(() => {})
    opListen.mockResolvedValue(() => {})
    library.listen.mockImplementation(async (h) => {
      handler = h
      return () => {}
    })
    library.emit.mockResolvedValue(undefined)
    commands.getVmStates.mockResolvedValue([])
    commands.listVms.mockResolvedValue([])
    const store = useVmsStore()
    await store.subscribe()
    handler?.({ payload: { from: 'main' } }) // our own change: nothing to do
    expect(commands.listVms).not.toHaveBeenCalled()
    handler?.({ payload: { from: 'settings-a' } })
    expect(commands.listVms).toHaveBeenCalledTimes(1)

    commands.updateVm.mockResolvedValue(entry('a', 'Alpine'))
    await store.update({ id: 'a', name: 'Alpine' } as never)
    expect(library.emit).toHaveBeenCalledWith({ from: 'main' })
    store.unsubscribe()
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
