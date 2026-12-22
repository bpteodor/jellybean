import { beforeEach, describe, expect, it, vi } from 'vitest'
import { mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'

const commands = vi.hoisted(() => ({ startVm: vi.fn(), shutdownVm: vi.fn(), killVm: vi.fn() }))
vi.mock('../bindings', () => ({ commands }))

import { ApiError } from '../api'
import { attempt, showError } from '../notify'
import { useToastsStore } from '../stores/toasts'
import { runVmAction } from '../vmActions'
import MToastStack from '../components/ui/MToastStack.vue'

describe('notify', () => {
  beforeEach(() => setActivePinia(createPinia()))

  it('shows typed errors as toasts labelled with their kind', () => {
    const e = showError('Could not start Alpine', { kind: 'Qemu', message: 'exit 1' })
    expect(e).toBeInstanceOf(ApiError)
    expect(useToastsStore().items[0]).toMatchObject({
      kind: 'error',
      title: 'Could not start Alpine',
      message: 'exit 1',
      tag: 'QEMU error',
    })
  })

  it('uses a warning for Busy and "Unexpected error" for anything untyped', () => {
    showError('a', { kind: 'Busy', message: 'already running' })
    showError('b', new Error('ipc down'))
    const [busy, other] = useToastsStore().items
    expect(busy).toMatchObject({ kind: 'warning', tag: 'Busy' })
    expect(other).toMatchObject({ kind: 'error', tag: 'Unexpected error', message: 'ipc down' })
  })

  it('attempt returns the result, or undefined after a toast', async () => {
    expect(await attempt('x', async () => 42)).toBe(42)
    expect(useToastsStore().items).toHaveLength(0)
    expect(
      await attempt('Could not delete', async () => {
        throw { kind: 'Io', message: 'disk full' }
      }),
    ).toBeUndefined()
    expect(useToastsStore().items[0]).toMatchObject({
      title: 'Could not delete',
      tag: 'File error',
    })
  })

  it('renders the kind tag on the toast', () => {
    const pinia = createPinia()
    setActivePinia(pinia)
    showError('Could not start', { kind: 'NotFound', message: 'no such VM' })
    const w = mount(MToastStack, { global: { plugins: [pinia] } })
    expect(w.get('[data-test="toast-tag"]').text()).toBe('Not found')
  })
})

describe('runVmAction', () => {
  beforeEach(() => setActivePinia(createPinia()))

  it('toasts failures with the action verb', async () => {
    commands.killVm.mockRejectedValue({ kind: 'Qemu', message: 'still there' })
    expect(await runVmAction('forceStop', 'a', 'Alpine')).toBeUndefined()
    expect(useToastsStore().items[0]?.title).toBe('Could not force stop Alpine')
  })

  it('warns when a shutdown times out and returns the outcome', async () => {
    commands.shutdownVm.mockResolvedValue('timed_out')
    expect(await runVmAction('stop', 'a', 'Alpine')).toBe('timed_out')
    expect(useToastsStore().items[0]).toMatchObject({
      kind: 'warning',
      title: 'Alpine did not shut down',
    })
    commands.shutdownVm.mockResolvedValue('stopped')
    expect(await runVmAction('stop', 'a', 'Alpine')).toBe('stopped')
    expect(useToastsStore().items).toHaveLength(1)
  })
})
