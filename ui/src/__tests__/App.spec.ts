import { afterEach, describe, expect, it, vi } from 'vitest'
import { enableAutoUnmount, flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'

const unlistenState = vi.hoisted(() => vi.fn())
const stateListen = vi.hoisted(() => vi.fn().mockResolvedValue(() => {}))
vi.mock('../bindings', () => ({
  commands: {
    appVersion: vi.fn().mockResolvedValue('1.2.3'),
    getVmStates: vi.fn().mockResolvedValue([]),
    listVms: vi.fn().mockResolvedValue([]),
  },
  events: {
    opProgress: { listen: vi.fn().mockResolvedValue(() => {}) },
    vmState: { listen: stateListen },
    vmSerial: { listen: vi.fn().mockResolvedValue(() => {}) },
  },
}))

import App from '../App.vue'
import { routes } from '../router'

enableAutoUnmount(afterEach)

describe('App', () => {
  it('shows the backend version in the sidebar footer', async () => {
    const router = createRouter({ history: createMemoryHistory(), routes })
    const wrapper = mount(App, { global: { plugins: [createPinia(), router] } })
    await router.isReady()
    await flushPromises()
    expect(wrapper.find('.sidebar__footer').text()).toContain('Jellybean v1.2.3')
  })

  it('titles the toolbar after the page and makes it a drag region', async () => {
    const router = createRouter({ history: createMemoryHistory(), routes })
    const wrapper = mount(App, { global: { plugins: [createPinia(), router] } })
    await router.push('/host')
    await flushPromises()
    const toolbar = wrapper.get('header.toolbar')
    expect(toolbar.attributes('data-tauri-drag-region')).toBeDefined()
    expect(toolbar.get('.toolbar__title').text()).toBe('Host')
    await toolbar.get('[data-test="tb-new"]').trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.path).toBe('/library')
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
