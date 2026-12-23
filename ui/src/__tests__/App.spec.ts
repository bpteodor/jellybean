import { afterEach, describe, expect, it, vi } from 'vitest'
import { enableAutoUnmount, flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'

const unlistenState = vi.hoisted(() => vi.fn())
const stateListen = vi.hoisted(() => vi.fn().mockResolvedValue(() => {}))
const menu = vi.hoisted(() => ({
  handler: null as null | ((e: { payload: { action: string } }) => void),
}))
vi.mock('../bindings', () => ({
  commands: {
    appVersion: vi.fn().mockResolvedValue('1.2.3'),
    getVmStates: vi.fn().mockResolvedValue([]),
    listVms: vi.fn().mockResolvedValue([]),
    vmPreset: vi.fn().mockResolvedValue({
      config: { name: 'Linux', system: { cores: 2, memory_mib: 2048 } },
      disk_gib: 32,
    }),
    hostInfo: vi.fn().mockReturnValue(new Promise(() => {})),
  },
  events: {
    opProgress: { listen: vi.fn().mockResolvedValue(() => {}) },
    libraryChanged: { listen: vi.fn().mockResolvedValue(() => {}), emit: vi.fn() },
    vmState: { listen: stateListen },
    vmSerial: { listen: vi.fn().mockResolvedValue(() => {}) },
    vmThumbnail: { listen: vi.fn().mockResolvedValue(() => {}) },
    vmMedia: { listen: vi.fn().mockResolvedValue(() => {}) },
    vmStats: { listen: vi.fn().mockResolvedValue(() => {}) },
    showVmSettings: { listen: vi.fn().mockResolvedValue(() => {}) },
    menuAction: {
      listen: vi.fn((h) => {
        menu.handler = h
        return Promise.resolve(() => {})
      }),
    },
  },
}))

import App from '../App.vue'
import { useLayoutStore } from '../stores/layout'
import { routes } from '../router'
import { a11yViolations } from './a11y'

enableAutoUnmount(afterEach)

describe('App', () => {
  it('shows the backend version in the sidebar footer', async () => {
    const router = createRouter({ history: createMemoryHistory(), routes })
    const wrapper = mount(App, { global: { plugins: [createPinia(), router] } })
    await router.isReady()
    await flushPromises()
    expect(wrapper.find('.sidebar__footer').text()).toContain('Jellybean v1.2.3')
  })

  it('titles the toolbar after the page, makes it a drag region and opens the dialogs', async () => {
    const pinia = createPinia()
    const router = createRouter({ history: createMemoryHistory(), routes })
    const wrapper = mount(App, { global: { plugins: [pinia, router] }, attachTo: document.body })
    await router.push('/gallery')
    await flushPromises()
    const toolbar = wrapper.get('header.toolbar')
    expect(toolbar.attributes('data-tauri-drag-region')).toBeDefined()
    expect(toolbar.get('.toolbar__title').text()).toBe('Component gallery')

    await toolbar.get('[data-test="tb-new"]').trigger('click')
    await flushPromises()
    expect(useLayoutStore(pinia).newVmOpen).toBe(true)
    expect(document.querySelector('[role="dialog"]')?.textContent).toContain('New VM')
    useLayoutStore(pinia).openNewVm(false)

    await wrapper.get('[data-test="about-host"]').trigger('click')
    await flushPromises()
    expect(document.querySelector('[role="dialog"]')?.textContent).toContain('About this host')
    useLayoutStore(pinia).openHost(false)
    await flushPromises()

    window.dispatchEvent(new KeyboardEvent('keydown', { key: ',', metaKey: true }))
    await flushPromises()
    expect(useLayoutStore(pinia).prefsOpen).toBe(true)
    expect(document.querySelector('[role="dialog"]')?.textContent).toContain('Preferences')
    useLayoutStore(pinia).openPrefs(false)
    await flushPromises()
    await wrapper.get('[data-test="open-prefs"]').trigger('click')
    expect(useLayoutStore(pinia).prefsOpen).toBe(true)
    useLayoutStore(pinia).openPrefs(false)
    await flushPromises()

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', metaKey: true }))
    await flushPromises()
    expect(document.querySelector('[data-test="palette"]')).not.toBeNull()
    ;(document.querySelector('[data-test="palette-about-host"]') as HTMLElement).click()
    await flushPromises()
    expect(document.querySelector('[data-test="palette"]')).toBeNull()
    expect(useLayoutStore(pinia).hostOpen).toBe(true)
    wrapper.unmount()
  })

  it('runs menu bar items', async () => {
    localStorage.clear()
    const pinia = createPinia()
    const router = createRouter({ history: createMemoryHistory(), routes })
    const wrapper = mount(App, { global: { plugins: [pinia, router] }, attachTo: document.body })
    await router.isReady()
    await flushPromises()
    const fire = async (action: string) => {
      menu.handler!({ payload: { action } })
      await flushPromises()
    }
    const layout = useLayoutStore(pinia)

    await fire('help.shortcuts')
    const dialog = document.querySelector('[role="dialog"]')!
    expect(dialog.textContent).toContain('Keyboard shortcuts')
    expect(dialog.textContent).toContain('Command palette')
    ;(dialog.querySelector('[aria-label="Close"]') as HTMLElement | null)?.click()
    await flushPromises()

    await fire('view.palette')
    expect(document.querySelector('[data-test="palette"]')).not.toBeNull()
    await fire('view.palette')
    expect(document.querySelector('[data-test="palette"]')).toBeNull()

    const sidebar = wrapper.get('[data-test="sidebar"]')
    expect(sidebar.isVisible()).toBe(true)
    await fire('view.sidebar')
    expect(sidebar.isVisible()).toBe(false)
    expect(localStorage.getItem('jellybean.sidebarHidden')).toBe('true')
    await wrapper.get('[data-test="sidebar-toggle"]').trigger('click')
    expect(sidebar.isVisible()).toBe(true)

    await fire('app.preferences')
    expect(layout.prefsOpen).toBe(true)
    layout.openPrefs(false)
    await fire('help.host')
    expect(layout.hostOpen).toBe(true)
    layout.openHost(false)
    await fire('file.new')
    expect(layout.newVmOpen).toBe(true)
    layout.openNewVm(false)
    wrapper.unmount()
  })

  it('has no axe violations in the shell, the palette and the shortcuts list', async () => {
    const pinia = createPinia()
    const router = createRouter({ history: createMemoryHistory(), routes })
    const wrapper = mount(App, { global: { plugins: [pinia, router] }, attachTo: document.body })
    await router.isReady()
    await flushPromises()
    const found = await a11yViolations()
    menu.handler!({ payload: { action: 'view.palette' } })
    await flushPromises()
    found.push(...(await a11yViolations()).map((v) => `palette: ${v}`))
    menu.handler!({ payload: { action: 'view.palette' } })
    menu.handler!({ payload: { action: 'help.shortcuts' } })
    await flushPromises()
    found.push(...(await a11yViolations()).map((v) => `shortcuts: ${v}`))
    expect(found).toEqual([])
    wrapper.unmount()
  })

  it('has no debug pages any more', () => {
    expect(routes.map((r) => r.path)).not.toContain('/library')
    expect(routes.map((r) => r.path)).not.toContain('/host')
  })

  it('hides the sidebar in a narrow window and opens it as an overlay', async () => {
    const original = window.innerWidth
    Object.defineProperty(window, 'innerWidth', { configurable: true, value: 650 })
    try {
      const router = createRouter({ history: createMemoryHistory(), routes })
      const wrapper = mount(App, {
        global: { plugins: [createPinia(), router] },
        attachTo: document.body,
      })
      await router.isReady()
      await flushPromises()
      const sidebar = wrapper.get('[data-test="sidebar"]')
      expect(sidebar.isVisible()).toBe(false)
      await wrapper.get('[data-test="sidebar-toggle"]').trigger('click')
      expect(sidebar.isVisible()).toBe(true)
      expect(sidebar.classes()).toContain('sidebar--overlay')
      await wrapper.get('[data-test="scrim"]').trigger('click')
      expect(sidebar.isVisible()).toBe(false)
      await wrapper.get('[data-test="sidebar-toggle"]').trigger('click')
      expect(sidebar.isVisible()).toBe(true)
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }))
      await flushPromises()
      expect(sidebar.isVisible()).toBe(false)
      wrapper.unmount()
    } finally {
      Object.defineProperty(window, 'innerWidth', { configurable: true, value: original })
    }
  })

  it('subscribes to backend events on start and unsubscribes on unmount', async () => {
    stateListen.mockReset().mockResolvedValue(unlistenState)
    const router = createRouter({ history: createMemoryHistory(), routes })
    const wrapper = mount(App, { global: { plugins: [createPinia(), router] } })
    await flushPromises()
    expect(stateListen).toHaveBeenCalledTimes(1)
    wrapper.unmount()
    expect(unlistenState).toHaveBeenCalled()
  })
})
