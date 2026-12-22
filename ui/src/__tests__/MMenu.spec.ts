import { afterEach, describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import MMenu from '../components/ui/MMenu.vue'

const items = [
  { id: 'start', label: 'Start' },
  { id: 'stop', label: 'Stop', disabled: true },
  { id: 'sep', separator: true },
  { id: 'delete', label: 'Delete', danger: true },
]

function key(el: Element, k: string) {
  el.dispatchEvent(new KeyboardEvent('keydown', { key: k, bubbles: true }))
}

describe('MMenu', () => {
  afterEach(() => {
    document.body.innerHTML = ''
  })

  it('focuses the first enabled item and skips disabled ones with arrows', async () => {
    const w = mount(MMenu, { props: { open: true, items, x: 10, y: 10 }, attachTo: document.body })
    await w.vm.$nextTick()
    await w.vm.$nextTick()
    const menu = document.querySelector('[role="menu"]')!
    expect(document.activeElement?.textContent).toContain('Start')
    key(menu, 'ArrowDown')
    expect(document.activeElement?.textContent).toContain('Delete')
    key(menu, 'ArrowDown')
    expect(document.activeElement?.textContent).toContain('Start')
    key(menu, 'ArrowUp')
    expect(document.activeElement?.textContent).toContain('Delete')
    ;(document.activeElement as HTMLButtonElement).click()
    expect(w.emitted('select')).toEqual([['delete']])
    expect(w.emitted('close')).toHaveLength(1)
    expect(document.querySelectorAll('[role="separator"]')).toHaveLength(1)
    w.unmount()
  })

  it('closes on Escape and on an outside click; ignores disabled items', async () => {
    const w = mount(MMenu, { props: { open: true, items }, attachTo: document.body })
    await w.vm.$nextTick()
    ;(document.querySelector('[data-test="menu-stop"]') as HTMLButtonElement).click()
    expect(w.emitted('select')).toBeUndefined()
    key(document.querySelector('[role="menu"]')!, 'Escape')
    document
      .querySelector('.m-menu__catcher')!
      .dispatchEvent(new MouseEvent('mousedown', { bubbles: true }))
    expect(w.emitted('close')).toHaveLength(2)
    w.unmount()
  })

  it('puts passed attributes on the teleported menu', () => {
    const w = mount(MMenu, {
      props: { open: true, items },
      attrs: { 'data-test': 'my-menu' },
      attachTo: document.body,
    })
    expect(document.querySelector('.m-menu')?.getAttribute('data-test')).toBe('my-menu')
    w.unmount()
  })

  it('marks radio items', async () => {
    const w = mount(MMenu, {
      props: {
        open: true,
        items: [
          { id: 'a', label: 'A', checked: true },
          { id: 'b', label: 'B', checked: false },
        ],
      },
      attachTo: document.body,
    })
    const radios = document.querySelectorAll('[role="menuitemradio"]')
    expect(Array.from(radios).map((r) => r.getAttribute('aria-checked'))).toEqual(['true', 'false'])
    w.unmount()
  })
})
