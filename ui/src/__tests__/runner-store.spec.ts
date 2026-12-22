import { describe, expect, it, vi, beforeEach } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'

const listen = vi.hoisted(() => vi.fn())
const commands = vi.hoisted(() => ({ getVmStates: vi.fn() }))
vi.mock('../bindings', () => ({ commands, events: { vmState: { listen } } }))

import { isActive, useRunnerStore } from '../stores/runner'

describe('runner store', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    listen.mockReset()
    commands.getVmStates.mockReset()
  })

  it('loads states once and follows vm-state events', async () => {
    let handler: ((e: { payload: unknown }) => void) | undefined
    listen.mockImplementation(async (h) => {
      handler = h
      return () => {}
    })
    commands.getVmStates.mockResolvedValue([{ id: 'a', state: { state: 'running' }, accel: null }])
    const store = useRunnerStore()
    expect(store.runOf('a').state.state).toBe('stopped')
    await store.listen()
    await store.listen()
    expect(listen).toHaveBeenCalledTimes(1)
    expect(store.runOf('a').state.state).toBe('running')

    handler?.({ payload: { id: 'a', state: { state: 'paused' }, accel: null } })
    expect(store.runOf('a').state.state).toBe('paused')
    expect(store.runOf('b').state.state).toBe('stopped')
  })

  it('knows which states have a QEMU process', () => {
    expect(isActive('running')).toBe(true)
    expect(isActive('stopping')).toBe(true)
    expect(isActive('stopped')).toBe(false)
    expect(isActive('crashed')).toBe(false)
  })
})
