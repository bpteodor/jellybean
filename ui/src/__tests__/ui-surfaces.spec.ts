import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import MBadge from '../components/ui/MBadge.vue'
import MCard from '../components/ui/MCard.vue'
import MConfirmDialog from '../components/ui/MConfirmDialog.vue'
import MDialog from '../components/ui/MDialog.vue'
import MEmptyState from '../components/ui/MEmptyState.vue'
import MStatusDot from '../components/ui/MStatusDot.vue'
import MTabs from '../components/ui/MTabs.vue'
import MToastStack from '../components/ui/MToastStack.vue'
import MTooltip from '../components/ui/MTooltip.vue'
import { useToastsStore } from '../stores/toasts'

describe('MCard / MBadge / MEmptyState', () => {
  it('renders a card title and actions', () => {
    const w = mount(MCard, {
      props: { title: 'Specs' },
      slots: { actions: '<button>Edit</button>', default: 'body' },
    })
    expect(w.get('.m-card__title').text()).toBe('Specs')
    expect(w.get('.m-card__actions').text()).toBe('Edit')
  })

  it('uses arch tones on badges', () => {
    expect(mount(MBadge, { props: { tone: 'arm' } }).classes()).toContain('m-badge--arm')
  })

  it('renders an empty state with actions', () => {
    const w = mount(MEmptyState, {
      props: { title: 'No VMs', description: 'Create one' },
      slots: { actions: '<button>New</button>' },
    })
    expect(w.get('.m-empty__title').text()).toBe('No VMs')
    expect(w.get('.m-empty__text').text()).toBe('Create one')
    expect(w.get('.m-empty__actions').text()).toBe('New')
  })
})

describe('MStatusDot', () => {
  it('maps run states to tones and pulses during transitions', () => {
    const running = mount(MStatusDot, { props: { state: 'running', label: 'Running' } })
    expect(running.classes()).toContain('m-status-dot--success')
    expect(running.attributes('aria-label')).toBe('Running')
    const starting = mount(MStatusDot, { props: { state: 'starting' } })
    expect(starting.classes()).toContain('m-status-dot--pulse')
    expect(starting.attributes('aria-hidden')).toBe('true')
    expect(mount(MStatusDot, { props: { state: 'crashed' } }).classes()).toContain(
      'm-status-dot--danger',
    )
    expect(mount(MStatusDot, { props: { tone: 'x86' } }).classes()).toContain('m-status-dot--x86')
  })
})

describe('MTooltip', () => {
  beforeEach(() => vi.useFakeTimers())
  afterEach(() => vi.useRealTimers())

  it('opens after the delay on hover and closes on leave', async () => {
    const w = mount(MTooltip, {
      props: { text: 'Runs on the hypervisor' },
      slots: { default: 'x' },
    })
    await w.trigger('mouseenter')
    expect(w.find('[role="tooltip"]').exists()).toBe(false)
    vi.advanceTimersByTime(400)
    await w.vm.$nextTick()
    expect(w.get('[role="tooltip"]').text()).toBe('Runs on the hypervisor')
    await w.trigger('mouseleave')
    expect(w.find('[role="tooltip"]').exists()).toBe(false)
  })
})

describe('MDialog', () => {
  afterEach(() => {
    document.body.innerHTML = ''
  })

  it('teleports to body, closes on Esc and backdrop unless persistent', async () => {
    const w = mount(MDialog, {
      props: { open: true, title: 'Hello' },
      slots: { default: '<button id="inner">ok</button>' },
      attachTo: document.body,
    })
    await w.vm.$nextTick()
    const dialog = document.querySelector('[role="dialog"]') as HTMLElement
    expect(dialog.getAttribute('aria-modal')).toBe('true')
    expect(document.activeElement?.id).toBe('inner')
    dialog.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))
    const overlay = document.querySelector('.m-dialog__overlay') as HTMLElement
    overlay.dispatchEvent(new MouseEvent('mousedown', { bubbles: true }))
    expect(w.emitted('update:open')).toEqual([[false], [false]])

    await w.setProps({ persistent: true })
    dialog.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))
    expect(w.emitted('update:open')).toHaveLength(2)
    w.unmount()
  })

  it('renders nothing when closed', () => {
    const w = mount(MDialog, { props: { open: false }, attachTo: document.body })
    expect(document.querySelector('[role="dialog"]')).toBeNull()
    w.unmount()
  })
})

describe('MConfirmDialog', () => {
  afterEach(() => {
    document.body.innerHTML = ''
  })

  it('emits confirm, or cancel + update:open', async () => {
    const w = mount(MConfirmDialog, {
      props: { open: true, title: 'Delete VM?', message: 'Moves it to the Trash', danger: true },
      attachTo: document.body,
    })
    const buttons = Array.from(document.querySelectorAll('.m-dialog__footer button'))
    expect(buttons.map((b) => b.textContent?.trim())).toEqual(['Cancel', 'OK'])
    expect(buttons[1]!.className).toContain('m-button--danger')
    ;(buttons[1] as HTMLButtonElement).click()
    expect(w.emitted('confirm')).toHaveLength(1)
    ;(buttons[0] as HTMLButtonElement).click()
    expect(w.emitted('cancel')).toHaveLength(1)
    expect(w.emitted('update:open')).toEqual([[false]])
    w.unmount()
  })
})

describe('MTabs', () => {
  const tabs = [
    { id: 'overview', label: 'Overview' },
    { id: 'serial', label: 'Serial' },
    { id: 'logs', label: 'Logs', disabled: true },
  ]

  it('shows the active slot and moves with arrow keys, skipping disabled tabs', async () => {
    const w = mount(MTabs, {
      props: { modelValue: 'overview', tabs },
      slots: { overview: '<p>O</p>', serial: '<p>S</p>' },
    })
    expect(w.get('[role="tabpanel"]').text()).toBe('O')
    expect(w.get('[aria-selected="true"]').text()).toBe('Overview')
    await w.get('[role="tablist"]').trigger('keydown', { key: 'ArrowRight' })
    await w.get('[role="tablist"]').trigger('keydown', { key: 'ArrowLeft' })
    await w.findAll('[role="tab"]')[1]!.trigger('click')
    expect(w.emitted('update:modelValue')).toEqual([['serial'], ['serial'], ['serial']])
  })
})

describe('toasts store + MToastStack', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    vi.useFakeTimers()
  })
  afterEach(() => vi.useRealTimers())

  it('auto-dismisses info toasts, keeps errors, caps at five', () => {
    const store = useToastsStore()
    store.push({ title: 'Saved' })
    const err = store.push({ kind: 'error', title: 'Failed', message: 'Busy' })
    vi.advanceTimersByTime(5000)
    expect(store.items.map((t) => t.id)).toEqual([err])
    for (let i = 0; i < 6; i++) store.push({ title: `t${i}`, timeout: 0 })
    expect(store.items).toHaveLength(5)
    expect(store.items[0]!.title).toBe('t1')
    store.clear()
    expect(store.items).toHaveLength(0)
  })

  it('renders the stack and dismisses on click', async () => {
    const pinia = createPinia()
    setActivePinia(pinia)
    const store = useToastsStore()
    store.push({ kind: 'error', title: 'Could not start', message: 'QEMU not found' })
    const w = mount(MToastStack, { global: { plugins: [pinia] } })
    expect(w.get('[role="alert"]').text()).toContain('Could not start')
    await w.get('[aria-label="Dismiss"]').trigger('click')
    expect(store.items).toHaveLength(0)
  })
})
