import { beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'

type H = (e: { payload: { id: string } }) => void
const handlers = vi.hoisted(() => ({ thumb: null as null | H }))
const noop = vi.hoisted(() => ({ listen: vi.fn().mockResolvedValue(() => {}) }))
const commands = vi.hoisted(() => ({
  listVms: vi.fn(),
  vmDrives: vi.fn().mockResolvedValue([]),
  getVmStates: vi.fn().mockResolvedValue([]),
  vmThumbnail: vi.fn(),
}))
vi.mock('../bindings', () => ({
  commands,
  events: {
    vmState: noop,
    vmSerial: noop,
    opProgress: noop,
    libraryChanged: noop,
    vmMedia: noop,
    vmThumbnail: {
      listen: vi.fn(async (h: H) => {
        handlers.thumb = h
        return () => {}
      }),
    },
  },
}))

import VmHero from '../components/detail/VmHero.vue'
import VmListItem, { PREVIEW_DELAY } from '../components/sidebar/VmListItem.vue'
import { useVmsStore } from '../stores/vms'

const entry = (id: string) => ({
  path: `/l/${id}`,
  folder_name: id,
  error: null,
  last_used: null,
  config: { id, name: id },
})
const PNG = 'data:image/png;base64,iVBORw=='

describe('screen thumbnails', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    commands.listVms.mockResolvedValue([entry('a'), entry('b')])
    commands.vmThumbnail.mockReset()
  })

  it('loads the last picture of every VM, then follows renewals', async () => {
    commands.vmThumbnail.mockImplementation(async (id: string) => (id === 'a' ? PNG : null))
    const store = useVmsStore()
    await store.subscribe()
    // Windows that did not ask for thumbnails ignore renewals.
    handlers.thumb!({ payload: { id: 'b' } })
    await flushPromises()
    expect(commands.vmThumbnail).not.toHaveBeenCalled()
    await store.loadThumbs()
    expect(store.thumbs).toEqual({ a: PNG })
    commands.vmThumbnail.mockResolvedValue(`${PNG}2`)
    handlers.thumb!({ payload: { id: 'b' } })
    await flushPromises()
    expect(store.thumbs.b).toBe(`${PNG}2`)
    // A failed fetch keeps what is there.
    commands.vmThumbnail.mockRejectedValue(new Error('gone'))
    await store.loadThumb('a')
    expect(store.thumbs.a).toBe(PNG)
    store.unsubscribe()
  })

  it('shows the picture in the detail hero and opens the console from it', async () => {
    const props = { name: 'Alpine', arch: 'aarch64', state: 'running' } as const
    const plain = mount(VmHero, { props })
    expect(plain.find('[data-test="hero-thumb"]').exists()).toBe(true)
    expect(plain.find('[data-test="hero-screen"]').exists()).toBe(false)
    const w = mount(VmHero, { props: { ...props, thumb: PNG } })
    expect(w.find('[data-test="hero-screen"] img').attributes('src')).toBe(PNG)
    await w.find('[data-test="hero-screen"]').trigger('click')
    expect(w.emitted('console')).toHaveLength(1)
    await w.setProps({ state: 'stopped' })
    expect(w.find('img').classes()).toContain('hero__screen-img--old')
    expect(w.find('[data-test="hero-screen"]').attributes('title')).toBe('Last screen of Alpine')
  })

  it('previews the picture when hovering a sidebar row', async () => {
    vi.useFakeTimers()
    const w = mount(VmListItem, { props: { name: 'Alpine', thumb: PNG }, attachTo: document.body })
    await w.trigger('mouseenter')
    expect(document.querySelector('[data-test="vm-preview"]')).toBeNull()
    vi.advanceTimersByTime(PREVIEW_DELAY)
    await flushPromises()
    const preview = document.querySelector('[data-test="vm-preview"]')
    expect(preview?.querySelector('img')?.getAttribute('src')).toBe(PNG)
    await w.trigger('mouseleave')
    expect(document.querySelector('[data-test="vm-preview"]')).toBeNull()
    // Without a picture nothing pops up.
    await w.setProps({ thumb: null })
    await w.trigger('mouseenter')
    vi.advanceTimersByTime(PREVIEW_DELAY)
    await flushPromises()
    expect(document.querySelector('[data-test="vm-preview"]')).toBeNull()
    w.unmount()
    vi.useRealTimers()
  })
})
