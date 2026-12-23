import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { a11yViolations } from './a11y'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'

const commands = vi.hoisted(() => ({
  listVms: vi.fn(),
  vmDrives: vi.fn().mockResolvedValue([]),
  suggestCloneName: vi.fn(),
  cloneVm: vi.fn(),
}))
vi.mock('../bindings', () => ({ commands }))

import CloneDialog from '../components/shell/CloneDialog.vue'
import { useLayoutStore } from '../stores/layout'
import { useOpsStore } from '../stores/ops'
import { useToastsStore } from '../stores/toasts'
import { useVmsStore } from '../stores/vms'

const entry = (id: string, name: string) => ({
  path: `/VMs/${name}.jellybean`,
  folder_name: name,
  error: null,
  last_used: null,
  config: { id, name },
})
const q = (sel: string) => document.querySelector(sel) as HTMLElement

async function mountDialog() {
  const pinia = createPinia()
  setActivePinia(pinia)
  commands.listVms.mockResolvedValue([entry('a', 'Alpine')])
  await useVmsStore().load()
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: '/', component: { template: '<div />' } },
      { path: '/vm/:id', component: { template: '<div />' } },
    ],
  })
  await router.push('/')
  const w = mount(CloneDialog, { global: { plugins: [pinia, router] }, attachTo: document.body })
  useLayoutStore().openClone('a')
  await flushPromises()
  return { w, router }
}

describe('CloneDialog', () => {
  beforeEach(() => {
    commands.suggestCloneName.mockReset().mockResolvedValue('Alpine copy 2')
    commands.cloneVm.mockReset()
  })
  afterEach(() => {
    document.body.innerHTML = ''
  })

  it('has no axe violations', async () => {
    await mountDialog()
    expect(await a11yViolations()).toEqual([])
  })

  it('suggests a free name and makes a full copy by default', async () => {
    commands.cloneVm.mockImplementation(async (opId: string) => {
      useOpsStore().progress({ op_id: opId, percent: 50 })
      return entry('b', 'Alpine copy 2')
    })
    commands.listVms.mockResolvedValue([entry('a', 'Alpine'), entry('b', 'Alpine copy 2')])
    const { router } = await mountDialog()
    expect(q('[role="dialog"]').textContent).toContain('Clone Alpine')
    expect((q('[data-test="clone-name"] input') as HTMLInputElement).value).toBe('Alpine copy 2')
    expect(q('[data-test="clone-full"]').getAttribute('aria-checked')).toBe('true')
    q('[data-test="clone-submit"]').click()
    await flushPromises()
    expect(commands.cloneVm).toHaveBeenCalledWith(expect.any(String), 'a', 'Alpine copy 2', false)
    expect(useLayoutStore().cloneVmId).toBeNull()
    expect(router.currentRoute.value.path).toBe('/vm/b')
    expect(useToastsStore().items.at(-1)?.title).toBe('Cloned Alpine as Alpine copy 2')
    expect(Object.keys(useOpsStore().ops)).toHaveLength(0)
  })

  it('makes a linked clone and keeps the dialog open on failure', async () => {
    commands.cloneVm.mockRejectedValue({ kind: 'Busy', message: '"Alpine" is running.' })
    await mountDialog()
    q('[data-test="clone-linked"]').click()
    await flushPromises()
    expect(document.body.textContent).toContain("Don't start, change or delete the original")
    q('[data-test="clone-submit"]').click()
    await flushPromises()
    expect(commands.cloneVm.mock.calls[0]![3]).toBe(true)
    expect(q('[data-test="clone-error"]').textContent).toContain('is running')
    expect(useLayoutStore().cloneVmId).toBe('a')
  })
})
