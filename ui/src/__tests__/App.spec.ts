import { describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'

vi.mock('../bindings', () => ({
  commands: {
    appVersion: vi.fn().mockResolvedValue('1.2.3'),
    getVmStates: vi.fn().mockResolvedValue([]),
  },
  events: {
    opProgress: { listen: vi.fn().mockResolvedValue(() => {}) },
    vmState: { listen: vi.fn().mockResolvedValue(() => {}) },
  },
}))

import App from '../App.vue'
import { routes } from '../router'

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
})
