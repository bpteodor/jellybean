import { describe, expect, it, vi, beforeEach } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'

const commands = vi.hoisted(() => ({ serialTail: vi.fn(), serialUntail: vi.fn() }))
const listen = vi.hoisted(() => vi.fn())
const noop = vi.hoisted(() => vi.fn().mockResolvedValue(() => {}))
vi.mock('../bindings', () => ({
  commands: { ...commands, getVmStates: vi.fn().mockResolvedValue([]) },
  events: {
    vmSerial: { listen },
    vmState: { listen: noop },
    opProgress: { listen: noop },
    libraryChanged: { listen: noop },
    vmThumbnail: { listen: noop },
    vmMedia: { listen: noop },
  },
}))

import { createPinia, setActivePinia } from 'pinia'
import SerialPanel from '../components/SerialPanel.vue'
import { useVmsStore } from '../stores/vms'
import { appendCapped, cleanSerial } from '../serial'

type Handler = (e: { payload: { id: string; chunk: string; reset: boolean } }) => void

describe('SerialPanel', () => {
  let emit: Handler
  const unlisten = vi.fn()

  beforeEach(async () => {
    setActivePinia(createPinia())
    commands.serialTail.mockReset().mockResolvedValue(null)
    commands.serialUntail.mockReset().mockResolvedValue(undefined)
    unlisten.mockReset()
    listen.mockReset().mockImplementation(async (h: Handler) => {
      emit = h
      return unlisten
    })
    await useVmsStore().subscribe()
  })

  it('streams its VM, clears, resets and stops on unmount', async () => {
    const wrapper = mount(SerialPanel, { props: { vmId: 'a', title: 'Alpine' } })
    await flushPromises()
    expect(commands.serialTail).toHaveBeenCalledWith('a')
    const out = () => wrapper.get('[data-test="serial-output"]').text()

    emit({ payload: { id: 'a', chunk: 'Booting\r\n\x1b[1;32mOK\x1b[0m\n', reset: false } })
    emit({ payload: { id: 'b', chunk: 'not mine', reset: false } })
    emit({ payload: { id: 'a', chunk: 'login: ', reset: false } })
    await flushPromises()
    expect(out()).toBe('Booting\nOK\nlogin:')

    await wrapper.get('[data-test="serial-clear"]').trigger('click')
    expect(out()).toBe('')
    emit({ payload: { id: 'a', chunk: 'x', reset: false } })
    emit({ payload: { id: 'a', chunk: 'second boot', reset: true } })
    await flushPromises()
    expect(out()).toBe('second boot')

    await wrapper.setProps({ vmId: 'b' })
    await flushPromises()
    expect(commands.serialUntail).toHaveBeenCalledWith('a')
    expect(commands.serialTail).toHaveBeenLastCalledWith('b')
    expect(out()).toBe('')

    wrapper.unmount()
    expect(commands.serialUntail).toHaveBeenLastCalledWith('b')
    expect(useVmsStore().serial.b).toBeUndefined()
    useVmsStore().unsubscribe()
    expect(unlisten).toHaveBeenCalled()
  })

  it('shows why streaming failed', async () => {
    commands.serialTail.mockRejectedValue({ kind: 'NotFound', message: 'No VM with id z.' })
    const wrapper = mount(SerialPanel, { props: { vmId: 'z' } })
    await flushPromises()
    expect(wrapper.get('[data-test="serial-error"]').text()).toBe('No VM with id z.')
    await wrapper.get('[data-test="serial-close"]').trigger('click')
    expect(wrapper.emitted('close')).toHaveLength(1)
  })
})

describe('serial text helpers', () => {
  it('strips escapes and control characters but keeps tabs and newlines', () => {
    expect(cleanSerial('a\x1b[2J\x1b[Hb\x1b]0;title\x07c\td\r\n\x08')).toBe('abc\td\n')
  })

  it('caps the buffer from the start', () => {
    expect(appendCapped('abc', 'def', 4)).toBe('cdef')
    expect(appendCapped('ab', 'c', 4)).toBe('abc')
  })
})
