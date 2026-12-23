import { beforeEach, describe, expect, it, vi } from 'vitest'
import { mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'

const commands = vi.hoisted(() => ({ openVmSettings: vi.fn() }))
vi.mock('../bindings', () => ({ commands }))
import SidebarResizer from '../components/shell/SidebarResizer.vue'
import { clampSidebar, useLayoutStore } from '../stores/layout'
import { useToastsStore } from '../stores/toasts'

describe('layout store', () => {
  beforeEach(() => {
    localStorage.clear()
    setActivePinia(createPinia())
  })

  it('clamps the sidebar width to 200–360 px', () => {
    expect(clampSidebar(100)).toBe(200)
    expect(clampSidebar(500)).toBe(360)
    expect(clampSidebar(250.4)).toBe(250)
    expect(clampSidebar(Number.NaN)).toBe(248)
  })

  it('opens the Settings tab of a VM page in the main window', async () => {
    const store = useLayoutStore()
    await store.openSettings('a')
    expect(store.detailTab).toBe('settings')
    expect(store.pendingVmPage).toBe('a')
    expect(commands.openVmSettings).not.toHaveBeenCalled()
    store.clearPendingVmPage()
    await store.openSettings(null)
    expect(store.pendingVmPage).toBeNull()
  })

  it('asks the main window from a console window, with a toast when that fails', async () => {
    window.history.replaceState({}, '', '/?window=console-a')
    try {
      commands.openVmSettings.mockResolvedValueOnce(null)
      await useLayoutStore().openSettings('a')
      expect(commands.openVmSettings).toHaveBeenCalledWith('a')
      expect(useLayoutStore().pendingVmPage).toBeNull()
      commands.openVmSettings.mockRejectedValueOnce({ kind: 'NotFound', message: 'no window' })
      await useLayoutStore().openSettings('a')
      expect(useToastsStore().items.at(-1)).toMatchObject({
        title: "Couldn't open the settings",
        message: 'no window',
      })
    } finally {
      window.history.replaceState({}, '', '/')
    }
  })

  it('persists the width and reads it back', () => {
    useLayoutStore().setSidebarWidth(999)
    expect(localStorage.getItem('jellybean.sidebarWidth')).toBe('360')
    setActivePinia(createPinia())
    expect(useLayoutStore().sidebarWidth).toBe(360)
  })

  it('collapses under 700 px and closes the overlay when wide again', () => {
    const store = useLayoutStore()
    store.setWindowWidth(1000)
    expect(store.narrow).toBe(false)
    expect(store.sidebarVisible).toBe(true)
    store.setWindowWidth(650)
    expect(store.sidebarVisible).toBe(false)
    store.toggleOverlay()
    expect(store.sidebarVisible).toBe(true)
    store.setWindowWidth(900)
    expect(store.overlayOpen).toBe(false)
  })
})

describe('SidebarResizer', () => {
  it('resizes by drag and by arrow keys', async () => {
    const w = mount(SidebarResizer, {
      props: { width: 240, min: 200, max: 360, defaultWidth: 248 },
      attachTo: document.body,
    })
    await w.trigger('pointerdown', { button: 0, clientX: 240 })
    window.dispatchEvent(new MouseEvent('pointermove', { clientX: 280 }))
    window.dispatchEvent(new MouseEvent('pointerup'))
    window.dispatchEvent(new MouseEvent('pointermove', { clientX: 400 }))
    await w.trigger('keydown', { key: 'ArrowLeft' })
    await w.trigger('dblclick')
    expect(w.emitted('update:width')).toEqual([[280], [224], [248]])
    expect(w.attributes('role')).toBe('separator')
    w.unmount()
  })
})
