import { describe, expect, it, vi } from 'vitest'
import { a11yViolations } from './a11y'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'

const commands = vi.hoisted(() => ({
  listVms: vi.fn(),
  vmDrives: vi.fn().mockResolvedValue([]),
  hostInfo: vi.fn(),
}))
vi.mock('../bindings', () => ({ commands }))

import HomeView from '../views/HomeView.vue'
import { useLayoutStore } from '../stores/layout'
import { emptyKind } from '../components/shell/emptyKind'
import type { HostInfo_Serialize } from '../bindings'

function host(over: Partial<HostInfo_Serialize>): HostInfo_Serialize {
  return {
    host_arch: 'aarch64',
    os: 'macos',
    qemu_found: true,
    version: { major: 10, minor: 1, patch: 0 },
    min_version: { major: 9, minor: 0, patch: 0 },
    version_supported: true,
    install_hint: null,
    warnings: [],
    ...over,
  } as HostInfo_Serialize
}

function vm(id: string) {
  return { config: { id, name: id, drives: [] }, path: `/x/${id}`, error: null }
}

async function mountHome() {
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: '/', component: HomeView },
      { path: '/library', component: { template: '<p/>' } },
    ],
  })
  const w = mount(HomeView, { global: { plugins: [createPinia(), router] } })
  await flushPromises()
  return { w, router }
}

describe('emptyKind', () => {
  it('prefers a missing QEMU over an empty library', () => {
    expect(emptyKind(host({ qemu_found: false }), 0)).toBe('no-qemu')
    expect(emptyKind(host({ qemu_found: false }), 3)).toBe('no-qemu')
    expect(
      emptyKind(host({ version_supported: false, install_hint: 'brew upgrade qemu' }), 2),
    ).toBe('old-qemu')
    expect(emptyKind(host({}), 0)).toBe('no-vms')
    expect(emptyKind(null, 0)).toBe('no-vms')
    expect(emptyKind(host({}), 1)).toBeNull()
  })
})

describe('HomeView', () => {
  it('shows "Create your first VM" with the panel art and a terminal line when the library is empty', async () => {
    commands.listVms.mockResolvedValue([])
    commands.hostInfo.mockResolvedValue(host({}))
    const { w, router } = await mountHome()
    expect(w.find('[data-test="empty-no-vms"] .network').exists()).toBe(true)
    expect(w.get('[data-test="empty-terminal"]').text()).toContain('no machines yet')
    await w.get('[data-test="create-first"]').trigger('click')
    expect(useLayoutStore().newVmOpen).toBe(true)
    expect(router.currentRoute.value.path).toBe('/')
  })

  it('shows install steps when QEMU is missing, and checks again', async () => {
    commands.listVms.mockResolvedValue([])
    commands.hostInfo.mockResolvedValue(
      host({ qemu_found: false, install_hint: 'brew install qemu' }),
    )
    const { w } = await mountHome()
    expect(w.get('[data-test="empty-qemu"]').text()).toContain('QEMU is not installed')
    expect(w.get('[data-test="install-command"]').text()).toBe('brew install qemu')
    expect(w.text()).toContain('brew.sh')
    commands.hostInfo.mockClear()
    await w.get('[data-test="recheck"]').trigger('click')
    expect(commands.hostInfo).toHaveBeenCalledTimes(1)
  })

  it('points to the sidebar when there are VMs', async () => {
    commands.listVms.mockResolvedValue([vm('a'), vm('b')])
    commands.hostInfo.mockResolvedValue(host({}))
    const { w } = await mountHome()
    expect(w.get('[data-test="home-select"]').text()).toContain('2 virtual machines')
  })
})

describe('HomeView accessibility', () => {
  it('has no axe violations in the empty, missing-QEMU and old-QEMU states', async () => {
    const found: string[] = []
    const cases: [string, Partial<HostInfo_Serialize>][] = [
      ['no-vms', {}],
      ['no-qemu', { qemu_found: false, install_hint: 'brew install qemu' }],
      ['old-qemu', { version_supported: false, install_hint: 'brew upgrade qemu' }],
    ]
    for (const [name, over] of cases) {
      commands.listVms.mockResolvedValue([])
      commands.hostInfo.mockResolvedValue(host(over))
      const { w } = await mountHome()
      document.body.appendChild(w.element)
      for (const v of await a11yViolations(w.element)) found.push(`${name}: ${v}`)
      w.unmount()
    }
    expect(found).toEqual([])
  })
})
