import { describe, expect, it, vi } from 'vitest'
import { a11yViolations } from './a11y'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'

const commands = vi.hoisted(() => ({
  listVms: vi.fn(),
  vmDrives: vi.fn().mockResolvedValue([]),
  startVm: vi.fn(),
  pauseVm: vi.fn(),
  deleteVm: vi.fn(),
  forgetVm: vi.fn(),
  showVmInFinder: vi.fn(),
  importDisk: vi.fn(),
  updateVm: vi.fn(),
}))
vi.mock('../bindings', () => ({
  commands,
  events: { libraryChanged: { emit: vi.fn().mockResolvedValue(undefined) } },
}))
const dialogOpen = vi.hoisted(() => vi.fn())
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: dialogOpen }))

import VmListItem from '../components/sidebar/VmListItem.vue'
import VmSidebarList from '../components/sidebar/VmSidebarList.vue'
import { useVmsStore } from '../stores/vms'
import { useStatsStore } from '../stores/stats'
import { syncSelection } from '../router'
import { useToastsStore } from '../stores/toasts'

describe('VmListItem', () => {
  it('shows name, OS mark, colour-coded arch badge and state dot', () => {
    const w = mount(VmListItem, {
      props: { name: 'Alpine', arch: 'aarch64', os: 'linux', state: 'running', selected: true },
    })
    expect(w.get('.vm-item__name').text()).toBe('Alpine')
    expect(w.find('.os-icon--linux').exists()).toBe(true)
    const badge = w.get('[data-test="arch"]')
    expect(badge.text()).toBe('ARM')
    expect(badge.classes()).toContain('m-badge--arm')
    expect(w.get('[data-test="dot"]').classes()).toContain('m-status-dot--success')
    expect(w.classes()).toContain('vm-item--selected')
    expect(w.attributes('aria-selected')).toBe('true')
  })

  it('uses the x86 accent and marks unreadable bundles', () => {
    const x86 = mount(VmListItem, { props: { name: 'Deb', arch: 'x86_64' } })
    expect(x86.get('[data-test="arch"]').classes()).toContain('m-badge--x86')
    const broken = mount(VmListItem, { props: { name: 'old', error: 'bad toml' } })
    expect(broken.classes()).toContain('vm-item--broken')
    expect(broken.attributes('title')).toBe('bad toml')
    expect(broken.find('[data-test="dot"]').exists()).toBe(false)
  })

  it('shows a CPU bar instead of the state while hovered', async () => {
    const w = mount(VmListItem, { props: { name: 'Alpine', state: 'running', cpu: 37.4 } })
    expect(w.find('[data-test="cpu"]').exists()).toBe(false)
    await w.trigger('mouseenter')
    expect(w.get('[data-test="cpu"]').text()).toBe('37 %')
    expect(w.get('.vm-item__cpu-fill').attributes('style')).toContain('width: 37.4%')
    expect(w.find('.vm-item__state').exists()).toBe(false)
    await w.trigger('mouseleave')
    expect(w.find('[data-test="cpu"]').exists()).toBe(false)
    // No sample yet: the state stays.
    const idle = mount(VmListItem, { props: { name: 'Deb', state: 'running' } })
    await idle.trigger('mouseenter')
    expect(idle.get('.vm-item__state').text()).toBe('Running')
  })
})

function cfg(id: string, name: string, arch = 'x86_64') {
  return {
    path: `/l/${id}`,
    folder_name: name,
    error: null,
    last_used: null,
    config: { id, name, arch, os: 'linux', icon: null, drives: [], system: { cores: 2 } },
  }
}

describe('VmSidebarList', () => {
  it('lists VMs with run states and selects through the route', async () => {
    const pinia = createPinia()
    setActivePinia(pinia)
    commands.listVms.mockResolvedValue([
      cfg('a', 'Alpine', 'aarch64'),
      cfg('b', 'Debian'),
      { path: '/l/x', folder_name: 'Broken', error: 'bad', config: null, last_used: null },
    ])
    await useVmsStore().ensureLoaded()
    useVmsStore().applyState({ id: 'b', state: { state: 'paused' }, accel: null })
    // CPU 150 % of one host core on a 2-core VM: 75 % of its cores.
    useStatsStore().push([{ id: 'b', cpu_percent: 150, rss_bytes: 1 }])
    const router = createRouter({
      history: createMemoryHistory(),
      routes: [
        { path: '/', component: { template: '<p/>' } },
        { path: '/vm/:id', name: 'vm', component: { template: '<p/>' } },
      ],
    })
    syncSelection(router)
    await router.push('/vm/a')
    const w = mount(VmSidebarList, { global: { plugins: [pinia, router] } })
    expect(w.findAll('.vm-item').map((i) => i.get('.vm-item__name').text())).toEqual([
      'Alpine',
      'Broken',
      'Debian',
    ])
    expect(w.get('[data-test="vm-item-a"]').classes()).toContain('vm-item--selected')
    expect(w.get('[data-test="vm-item-b"] .vm-item__state').text()).toBe('Paused')
    await w.get('[data-test="vm-item-b"]').trigger('mouseenter')
    expect(w.get('[data-test="vm-item-b"] [data-test="cpu"]').text()).toBe('75 %')
    await w.get('[data-test="vm-item-b"]').trigger('mouseleave')
    await w.get('[data-test="vm-item-b"]').trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.path).toBe('/vm/b')
    expect(w.get('[data-test="vm-item-b"]').classes()).toContain('vm-item--selected')
    await w.get('[data-test="vm-item-/l/x"]').trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.path).toBe('/vm/b')
  })

  it('shares one load between callers', async () => {
    setActivePinia(createPinia())
    commands.listVms.mockClear()
    commands.listVms.mockResolvedValue([])
    const store = useVmsStore()
    await Promise.all([store.ensureLoaded(), store.ensureLoaded()])
    await store.ensureLoaded()
    expect(commands.listVms).toHaveBeenCalledTimes(1)
    expect(store.loaded).toBe(true)
  })

  it('filters by the search field and re-sorts from the sort menu', async () => {
    localStorage.clear()
    const pinia = createPinia()
    setActivePinia(pinia)
    commands.listVms.mockResolvedValue([cfg('a', 'Alpine', 'aarch64'), cfg('b', 'Debian')])
    await useVmsStore().ensureLoaded()
    useVmsStore().applyState({ id: 'b', state: { state: 'starting' }, accel: null })
    const router = createRouter({
      history: createMemoryHistory(),
      routes: [{ path: '/', component: { template: '<p/>' } }],
    })
    const w = mount(VmSidebarList, {
      global: { plugins: [pinia, router] },
      attachTo: document.body,
    })
    const names = () => w.findAll('.vm-item__name').map((n) => n.text())
    await w.get('[data-test="vm-search"]').setValue('arm')
    expect(names()).toEqual(['Alpine'])
    await w.get('[data-test="vm-search"]').setValue('zzz')
    expect(w.get('[data-test="vm-no-match"]').text()).toContain('zzz')
    await w.get('[data-test="vm-search"]').trigger('keydown', { key: 'Escape' })
    expect(names()).toEqual(['Alpine', 'Debian'])

    // Starting Debian stamped it as last used.
    await w.get('[data-test="vm-sort"]').trigger('click')
    ;(document.querySelector('[data-test="menu-lastUsed"]') as HTMLButtonElement).click()
    await w.vm.$nextTick()
    expect(names()).toEqual(['Debian', 'Alpine'])
    expect(localStorage.getItem('jellybean.vmSort')).toBe('lastUsed')
    w.unmount()
  })

  it('runs actions from the context menu and confirms deletion', async () => {
    const pinia = createPinia()
    setActivePinia(pinia)
    commands.listVms.mockResolvedValue([cfg('a', 'Alpine'), cfg('b', 'Debian')])
    commands.startVm.mockRejectedValue({ kind: 'Qemu', message: 'qemu-system-x86_64 not found' })
    commands.deleteVm.mockResolvedValue(null)
    await useVmsStore().ensureLoaded()
    const router = createRouter({
      history: createMemoryHistory(),
      routes: [
        { path: '/', component: { template: '<p/>' } },
        { path: '/vm/:id', name: 'vm', component: { template: '<p/>' } },
      ],
    })
    syncSelection(router)
    await router.push('/vm/a')
    const w = mount(VmSidebarList, {
      global: { plugins: [pinia, router] },
      attachTo: document.body,
    })
    const menuItem = (id: string) =>
      document.querySelector(`[data-test="menu-${id}"]`) as HTMLButtonElement

    await w.get('[data-test="vm-item-a"]').trigger('contextmenu', { clientX: 20, clientY: 30 })
    expect(menuItem('pause').disabled).toBe(true)
    menuItem('start').click()
    await flushPromises()
    expect(commands.startVm).toHaveBeenCalledWith('a')
    const toasts = useToastsStore()
    expect(toasts.items[0]).toMatchObject({ kind: 'error', title: 'Could not start Alpine' })

    await w.get('[data-test="vm-item-a"]').trigger('contextmenu', { clientX: 20, clientY: 30 })
    menuItem('delete').click()
    await flushPromises()
    expect(document.querySelector('[role="dialog"]')?.textContent).toContain(
      'Move “Alpine” to the Trash?',
    )
    const confirm = Array.from(document.querySelectorAll('.m-dialog__footer button')).find((b) =>
      b.textContent?.includes('Move to Trash'),
    ) as HTMLButtonElement
    confirm.click()
    await flushPromises()
    expect(commands.deleteVm).toHaveBeenCalledWith('a')
    expect(router.currentRoute.value.path).toBe('/')
    expect(w.findAll('.vm-item__name').map((n) => n.text())).toEqual(['Debian'])
    expect(document.querySelector('[role="dialog"]')).toBeNull()
    w.unmount()
  })

  it('has no axe violations with VMs, a broken entry and the context menu open', async () => {
    const pinia = createPinia()
    setActivePinia(pinia)
    commands.listVms.mockResolvedValue([
      cfg('a', 'Alpine'),
      { path: '/l/x', folder_name: 'Broken', error: 'bad', config: null, last_used: null },
    ])
    await useVmsStore().ensureLoaded()
    const router = createRouter({
      history: createMemoryHistory(),
      routes: [
        { path: '/', component: { template: '<p/>' } },
        { path: '/vm/:id', name: 'vm', component: { template: '<p/>' } },
      ],
    })
    const w = mount(VmSidebarList, {
      global: { plugins: [pinia, router] },
      attachTo: document.body,
    })
    await flushPromises()
    const found = await a11yViolations()
    await w.get('[data-test="vm-item-a"]').trigger('contextmenu', { clientX: 5, clientY: 5 })
    found.push(...(await a11yViolations()).map((v) => `menu: ${v}`))
    expect(found).toEqual([])
    w.unmount()
  })

  it('removes VMs from outside the library instead of trashing them, broken ones too', async () => {
    const pinia = createPinia()
    setActivePinia(pinia)
    commands.listVms.mockResolvedValue([
      { ...cfg('e', 'External'), path: '/Volumes/Big/External.jellybean', external: true },
      {
        path: '/Volumes/Gone/Old.jellybean',
        folder_name: 'Old',
        error: '/Volumes/Gone/Old.jellybean is missing',
        config: null,
        last_used: null,
        external: true,
      },
    ])
    commands.forgetVm.mockResolvedValue(null)
    await useVmsStore().ensureLoaded()
    const router = createRouter({
      history: createMemoryHistory(),
      routes: [
        { path: '/', component: { template: '<p/>' } },
        { path: '/vm/:id', name: 'vm', component: { template: '<p/>' } },
      ],
    })
    const w = mount(VmSidebarList, {
      global: { plugins: [pinia, router] },
      attachTo: document.body,
    })
    const menuItem = (id: string) =>
      document.querySelector(`[data-test="menu-${id}"]`) as HTMLButtonElement | null
    const confirm = () =>
      (
        Array.from(document.querySelectorAll('.m-dialog__footer button')).find(
          (b) => b.textContent?.trim() === 'Remove',
        ) as HTMLButtonElement
      ).click()

    await w.get('[data-test="vm-item-e"]').trigger('contextmenu', { clientX: 5, clientY: 5 })
    expect(menuItem('delete')).toBeNull()
    menuItem('forget')!.click()
    await flushPromises()
    const dialog = document.querySelector('[role="dialog"]')!.textContent
    expect(dialog).toContain('Remove “External” from Jellybean?')
    expect(dialog).toContain('Its folder stays where it is (/Volumes/Big/External.jellybean)')
    confirm()
    await flushPromises()
    expect(commands.forgetVm).toHaveBeenCalledWith('/Volumes/Big/External.jellybean')
    expect(commands.deleteVm).not.toHaveBeenCalledWith('e')

    const broken = w.findAll('.vm-item').find((n) => n.text().includes('Old'))!
    await broken.trigger('contextmenu', { clientX: 5, clientY: 5 })
    expect(document.querySelectorAll('[role="menuitem"]').length).toBe(1)
    menuItem('forget')!.click()
    await flushPromises()
    confirm()
    await flushPromises()
    expect(commands.forgetVm).toHaveBeenLastCalledWith('/Volumes/Gone/Old.jellybean')
    expect(w.findAll('.vm-item')).toHaveLength(0)
    w.unmount()
  })

  it('moves the selection with arrow keys, starts with Enter and asks to delete with ⌫', async () => {
    const pinia = createPinia()
    setActivePinia(pinia)
    localStorage.clear()
    commands.listVms.mockResolvedValue([
      cfg('a', 'Alpine'),
      { path: '/l/x', folder_name: 'Broken', error: 'bad', config: null, last_used: null },
      cfg('c', 'Centos'),
    ])
    commands.startVm.mockReset()
    commands.startVm.mockResolvedValue(null)
    await useVmsStore().ensureLoaded()
    useVmsStore().applyState({ id: 'c', state: { state: 'running' }, accel: null })
    const router = createRouter({
      history: createMemoryHistory(),
      routes: [
        { path: '/', component: { template: '<p/>' } },
        { path: '/vm/:id', name: 'vm', component: { template: '<p/>' } },
      ],
    })
    syncSelection(router)
    await router.push('/')
    const w = mount(VmSidebarList, {
      global: { plugins: [pinia, router] },
      attachTo: document.body,
    })
    const list = w.get('[data-test="vm-list"]')
    const press = async (key: string) => {
      await list.trigger('keydown', { key })
      await flushPromises()
    }

    // From the search field, ↓ enters the list and selects the first VM.
    await w.get('[data-test="vm-search"]').trigger('keydown', { key: 'ArrowDown' })
    await flushPromises()
    expect(router.currentRoute.value.path).toBe('/vm/a')
    expect(document.activeElement).toBe(list.element)
    expect(list.attributes('aria-activedescendant')).toBe('vm-option-a')

    await press('ArrowDown') // skips the unreadable bundle
    expect(router.currentRoute.value.path).toBe('/vm/c')
    await press('ArrowDown') // stays on the last
    expect(router.currentRoute.value.path).toBe('/vm/c')

    await press('Enter') // c is running: nothing to start
    await press('Backspace') // and it can't be deleted while running
    expect(commands.startVm).not.toHaveBeenCalled()
    expect(document.querySelector('[role="dialog"]')).toBeNull()

    await press('Home')
    expect(router.currentRoute.value.path).toBe('/vm/a')
    await press('Enter')
    expect(commands.startVm).toHaveBeenCalledWith('a')
    await press('Backspace')
    expect(document.querySelector('[role="dialog"]')?.textContent).toContain(
      'Move “Alpine” to the Trash?',
    )
    w.unmount()
  })

  it('attaches an ISO and imports a disk from the context menu', async () => {
    const pinia = createPinia()
    setActivePinia(pinia)
    commands.listVms.mockResolvedValue([cfg('a', 'Alpine', 'aarch64')])
    await useVmsStore().ensureLoaded()
    const router = createRouter({
      history: createMemoryHistory(),
      routes: [{ path: '/', component: { template: '<p/>' } }],
    })
    const w = mount(VmSidebarList, {
      global: { plugins: [pinia, router] },
      attachTo: document.body,
    })
    const pick = async (id: string) => {
      await w.get('[data-test="vm-item-a"]').trigger('contextmenu', { clientX: 5, clientY: 5 })
      ;(document.querySelector(`[data-test="menu-${id}"]`) as HTMLButtonElement).click()
      await flushPromises()
    }

    dialogOpen.mockResolvedValueOnce('/Users/me/alpine.iso')
    commands.updateVm.mockImplementation(async (config: unknown) => ({
      ...cfg('a', 'Alpine'),
      config,
    }))
    await pick('attachIso')
    const updated = commands.updateVm.mock.calls[0]![0] as {
      drives: { id: string; interface: string; path: string }[]
    }
    expect(updated.drives).toEqual([
      expect.objectContaining({ id: 'cd0', interface: 'usb', path: '/Users/me/alpine.iso' }),
    ])
    expect(useToastsStore().items.at(-1)?.title).toBe('Attached alpine.iso')

    dialogOpen.mockResolvedValueOnce(null) // cancelled
    await pick('importDisk')
    expect(commands.importDisk).not.toHaveBeenCalled()

    dialogOpen.mockResolvedValueOnce('/tmp/old.vmdk')
    commands.importDisk.mockResolvedValue(cfg('a', 'Alpine'))
    await pick('importDisk')
    expect(commands.importDisk.mock.calls[0]!.slice(1)).toEqual(['a', '/tmp/old.vmdk', 'virtio'])
    expect(useToastsStore().items.at(-1)?.title).toBe('Imported old.vmdk')
    w.unmount()
  })
})
