import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import VmNotes from '../components/detail/VmNotes.vue'

describe('VmNotes', () => {
  beforeEach(() => {
    vi.useFakeTimers()
    setActivePinia(createPinia())
  })
  afterEach(() => vi.useRealTimers())

  it('saves once typing pauses', async () => {
    const save = vi.fn().mockResolvedValue(null)
    const w = mount(VmNotes, { props: { vmId: 'a', notes: 'old', save, delay: 500 } })
    const area = w.get('[data-test="notes"]')
    expect((area.element as HTMLTextAreaElement).value).toBe('old')
    await area.setValue('ne')
    vi.advanceTimersByTime(300)
    await area.setValue('new')
    expect(w.get('[data-test="notes-status"]').text()).toBe('Edited')
    vi.advanceTimersByTime(499)
    expect(save).not.toHaveBeenCalled()
    vi.advanceTimersByTime(1)
    await flushPromises()
    expect(save).toHaveBeenCalledTimes(1)
    expect(save).toHaveBeenCalledWith('a', 'new')
    expect(w.get('[data-test="notes-status"]').text()).toBe('Saved')
  })

  it('saves at once on blur and for the old VM when the VM changes', async () => {
    const save = vi.fn().mockResolvedValue(null)
    const w = mount(VmNotes, { props: { vmId: 'a', notes: '', save } })
    const area = w.get('[data-test="notes"]')
    await area.setValue('for a')
    await area.trigger('blur')
    await flushPromises()
    expect(save).toHaveBeenLastCalledWith('a', 'for a')

    await area.setValue('also for a')
    await w.setProps({ vmId: 'b', notes: 'b notes' })
    await flushPromises()
    expect(save).toHaveBeenLastCalledWith('a', 'also for a')
    expect((area.element as HTMLTextAreaElement).value).toBe('b notes')
    vi.advanceTimersByTime(5000)
    expect(save).toHaveBeenCalledTimes(2)
  })

  it('shows save errors and keeps the text', async () => {
    const save = vi.fn().mockRejectedValue({ kind: 'InvalidConfig', message: 'Too long' })
    const w = mount(VmNotes, { props: { vmId: 'a', notes: '', save } })
    await w.get('[data-test="notes"]').setValue('x')
    await w.get('[data-test="notes"]').trigger('blur')
    await flushPromises()
    expect(w.get('[data-test="notes-status"]').text()).toBe('Not saved: Too long')
    expect((w.get('[data-test="notes"]').element as HTMLTextAreaElement).value).toBe('x')
  })

  it('takes outside changes only when there are no unsaved edits', async () => {
    const save = vi.fn().mockResolvedValue(null)
    const w = mount(VmNotes, { props: { vmId: 'a', notes: 'one', save } })
    await w.setProps({ notes: 'two' })
    expect((w.get('[data-test="notes"]').element as HTMLTextAreaElement).value).toBe('two')
    await w.get('[data-test="notes"]').setValue('mine')
    await w.setProps({ notes: 'three' })
    expect((w.get('[data-test="notes"]').element as HTMLTextAreaElement).value).toBe('mine')
  })
})
