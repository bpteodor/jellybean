import { describe, expect, it } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import AppToolbar from '../components/shell/AppToolbar.vue'

const ids = (w: ReturnType<typeof mount>) =>
  w.findAll('[data-test^="tb-"]').map((b) => b.attributes('data-test'))

describe('AppToolbar', () => {
  it('shows only New VM and Import without a selected VM', () => {
    const w = mount(AppToolbar, { props: { title: 'VMs' } })
    expect(ids(w)).toEqual(['tb-new', 'tb-import'])
  })

  it('shows the context-menu actions that apply to a stopped VM', () => {
    const w = mount(AppToolbar, { props: { vmState: 'stopped' } })
    expect(ids(w)).toEqual([
      'tb-new',
      'tb-import',
      'tb-start',
      'tb-edit',
      'tb-clone',
      'tb-attachIso',
      'tb-importDisk',
      'tb-export',
      'tb-finder',
      'tb-delete',
    ])
  })

  it('shows the running actions and hides the ones that need the VM stopped', () => {
    const w = mount(AppToolbar, { props: { vmState: 'running' } })
    expect(ids(w)).toEqual([
      'tb-new',
      'tb-import',
      'tb-stop',
      'tb-pause',
      'tb-console',
      'tb-finder',
    ])
    const paused = mount(AppToolbar, { props: { vmState: 'paused' } })
    expect(ids(paused)).toContain('tb-resume')
    expect(ids(paused)).not.toContain('tb-pause')
  })

  it('offers Remove instead of Move to Trash for an external VM', () => {
    const w = mount(AppToolbar, { props: { vmState: 'stopped', vmExternal: true } })
    expect(ids(w)).toContain('tb-forget')
    expect(ids(w)).not.toContain('tb-delete')
  })

  it('emits the clicked action', async () => {
    const w = mount(AppToolbar, { props: { vmState: 'stopped' } })
    await w.get('[data-test="tb-new"]').trigger('click')
    await w.get('[data-test="tb-start"]').trigger('click')
    await w.get('[data-test="tb-clone"]').trigger('click')
    expect(w.emitted('new-vm')).toHaveLength(1)
    expect(w.emitted('vm-action')).toEqual([['start'], ['clone']])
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
