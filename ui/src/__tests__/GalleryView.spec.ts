import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import GalleryView from '../views/GalleryView.vue'
import { routes } from '../router'
import { useToastsStore } from '../stores/toasts'

describe('GalleryView', () => {
  it('is routed in dev builds', () => {
    expect(import.meta.env.DEV).toBe(true)
    expect(routes.some((r) => r.path === '/gallery')).toBe(true)
  })

  it('renders every component in a light and a dark section', async () => {
    const pinia = createPinia()
    const w = mount(GalleryView, { global: { plugins: [pinia] } })
    for (const theme of ['light', 'dark']) {
      const section = w.get(`[data-test="theme-${theme}"]`)
      expect(section.attributes('data-theme')).toBe(theme)
      for (const cls of [
        'm-button',
        'm-icon-button',
        'm-input',
        'm-select',
        'm-slider',
        'm-toggle',
        'm-badge',
        'm-status-dot',
        'm-tooltip',
        'm-card',
        'm-tabs',
        'm-empty',
        'm-toast',
      ]) {
        expect(section.find(`.${cls}`).exists(), `${theme}: ${cls}`).toBe(true)
      }
    }
    const errorToast = w.findAll('button').find((b) => b.text() === 'Error toast')!
    await errorToast.trigger('click')
    expect(useToastsStore(pinia).items[0]?.kind).toBe('error')
  })
})
