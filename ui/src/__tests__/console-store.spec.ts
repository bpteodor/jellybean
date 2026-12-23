import { beforeEach, describe, expect, it, vi } from 'vitest'
import { mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
vi.mock('@tauri-apps/plugin-dialog', () => ({ save: vi.fn() }))
vi.mock('../bindings', () => ({ commands: {}, events: {} }))
import ConsoleToolbar from '../components/console/ConsoleToolbar.vue'
import { loadPrefs, useConsoleStore } from '../stores/console'

describe('console prefs', () => {
  beforeEach(() => {
    localStorage.clear()
    setActivePinia(createPinia())
  })

  it('defaults to fit, windowed', () => {
    expect(loadPrefs('a')).toEqual({ scale: 'fit', fullscreen: false })
    localStorage.setItem('jellybean.console.a', '{not json')
    expect(loadPrefs('a')).toEqual({ scale: 'fit', fullscreen: false })
    localStorage.setItem('jellybean.console.a', '{"scale":"huge","fullscreen":"yes"}')
    expect(loadPrefs('a')).toEqual({ scale: 'fit', fullscreen: false })
  })

  it('remembers scale and full screen per VM', () => {
    const store = useConsoleStore()
    store.load('a')
    store.setScale('actual')
    store.setFullscreen(true)
    store.load('b')
    expect(store.scale).toBe('fit')
    expect(loadPrefs('a')).toEqual({ scale: 'actual', fullscreen: true })
    store.load('a')
    expect(store.scale).toBe('actual')
    expect(store.fullscreen).toBe(true)
  })

  it('toolbar switches the modes', async () => {
    const store = useConsoleStore()
    store.load('a')
    const w = mount(ConsoleToolbar, {
      props: { vmId: 'a', name: 'Alpine', state: 'running' },
    })
    expect(w.find('[data-test="scale-fit"]').attributes('aria-pressed')).toBe('true')
    await w.find('[data-test="scale-actual"]').trigger('click')
    expect(store.scale).toBe('actual')
    expect(w.find('[data-test="scale-actual"]').attributes('aria-pressed')).toBe('true')
    await w.find('[data-test="fullscreen"]').trigger('click')
    expect(store.fullscreen).toBe(true)
    expect(w.find('[data-test="fullscreen"]').attributes('aria-label')).toBe('Exit full screen')
    expect(loadPrefs('a')).toEqual({ scale: 'actual', fullscreen: true })
  })
})
