import { describe, expect, it } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import AppToolbar from '../components/shell/AppToolbar.vue'

describe('AppToolbar', () => {
  it('disables Start/Stop/Settings unless allowed', () => {
    const w = mount(AppToolbar, { props: { title: 'VMs' } })
    for (const id of ['tb-start', 'tb-stop', 'tb-settings']) {
      expect(w.get(`[data-test="${id}"]`).attributes('disabled')).toBeDefined()
    }
    expect(w.get('[data-test="tb-new"]').attributes('disabled')).toBeUndefined()
  })

  it('emits the actions that are enabled', async () => {
    const w = mount(AppToolbar, { props: { canStart: true, canStop: true, canEditSettings: true } })
    for (const id of ['tb-new', 'tb-start', 'tb-stop', 'tb-settings']) {
      await w.get(`[data-test="${id}"]`).trigger('click')
    }
    expect(Object.keys(w.emitted())).toEqual(
      expect.arrayContaining(['new-vm', 'start', 'stop', 'settings']),
    )
  })

  it('offers imports from a menu', async () => {
    const w = mount(AppToolbar, { attachTo: document.body })
    await w.get('[data-test="tb-import"]').trigger('click')
    await flushPromises()
    const item = [...document.querySelectorAll('[role="menuitem"]')].find((e) =>
      e.textContent?.includes('Import Exported VM…'),
    ) as HTMLElement
    item.click()
    await flushPromises()
    expect(w.emitted('import-archive')).toHaveLength(1)
    w.unmount()
  })
})
