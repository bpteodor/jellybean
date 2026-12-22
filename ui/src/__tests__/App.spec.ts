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
  it('shows the backend version in the footer', async () => {
    const router = createRouter({ history: createMemoryHistory(), routes })
    const wrapper = mount(App, { global: { plugins: [createPinia(), router] } })
    await router.isReady()
    await flushPromises()
    expect(wrapper.find('footer').text()).toContain('Jellybean v1.2.3')
  })
})
