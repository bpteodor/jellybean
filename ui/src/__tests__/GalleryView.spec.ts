import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import GalleryView from '../views/GalleryView.vue'
import { routes } from '../router'
import { useToastsStore } from '../stores/toasts'
import { a11yViolations } from './a11y'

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

describe('GalleryView accessibility', () => {
  it('has no axe violations', async () => {
    const w = mount(GalleryView, { global: { plugins: [createPinia()] }, attachTo: document.body })
    expect(await a11yViolations(w.element)).toEqual([])
    w.unmount()
  })
})

describe('a11yViolations', () => {
  it('finds a button without a name', async () => {
    const el = document.createElement('div')
    el.innerHTML = '<button type="button"></button>'
    document.body.appendChild(el)
    const found = await a11yViolations(el)
    el.remove()
    expect(found.some((v) => v.startsWith('button-name'))).toBe(true)
  })
})
