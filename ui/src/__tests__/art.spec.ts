import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import AppMark from '../components/art/AppMark.vue'
import NetworkGraph from '../components/art/NetworkGraph.vue'
import MTerminalLine from '../components/ui/MTerminalLine.vue'
import OsIcon from '../components/art/OsIcon.vue'
import { osIconName } from '../components/art/osIcons'

describe('osIconName', () => {
  it('uses a known icon, else the OS default', () => {
    expect(osIconName('linux')).toBe('linux')
    expect(osIconName('windows', null)).toBe('windows')
    expect(osIconName('other')).toBe('generic')
    expect(osIconName('other', 'bsd')).toBe('bsd')
    expect(osIconName('linux', 'no-such-icon')).toBe('linux')
    expect(osIconName(undefined)).toBe('generic')
    expect(osIconName('plan9')).toBe('generic')
  })
})

describe('art components', () => {
  it('OsIcon renders a labelled tile at the given size', () => {
    const w = mount(OsIcon, { props: { os: 'other', icon: 'bsd', size: 20 } })
    expect(w.classes()).toContain('os-icon--bsd')
    expect(w.attributes('aria-label')).toBe('BSD')
    expect(w.attributes('style')).toContain('width: 20px')
    expect(w.find('svg').exists()).toBe(true)
  })

  it('OsIcon can drop its tile', () => {
    const w = mount(OsIcon, { props: { os: 'linux', bare: true } })
    expect(w.classes()).toContain('os-icon--bare')
  })

  it('AppMark is a red tile with a line-art bean, or just the lines', () => {
    const tile = mount(AppMark, { props: { size: 32 } })
    expect(tile.find('rect.app-mark__tile').exists()).toBe(true)
    expect(tile.findAll('[data-test="mark-bean"] path')).toHaveLength(3)
    const line = mount(AppMark, { props: { line: true } })
    expect(line.find('rect').exists()).toBe(false)
    expect(line.classes()).toContain('app-mark--line')
  })

  it('NetworkGraph shows the dashed live path only while live, around its centre slot', () => {
    const idle = mount(NetworkGraph, { slots: { default: '<b class="centre">x</b>' } })
    expect(idle.find('[data-test="live-path"]').exists()).toBe(false)
    expect(idle.find('.network__node--live').exists()).toBe(false)
    expect(idle.find('.network__center .centre').exists()).toBe(true)
    const live = mount(NetworkGraph, { props: { live: true } })
    expect(live.find('[data-test="live-path"]').exists()).toBe(true)
    expect(live.findAll('.network__node--live').length).toBeGreaterThan(2)
    // Unique pattern ids per instance.
    expect(idle.find('pattern').attributes('id')).not.toBe(live.find('pattern').attributes('id'))
  })

  it('MTerminalLine renders an optional comment, the prompt and a cursor', () => {
    const w = mount(MTerminalLine, {
      props: { text: 'waiting for qemu', comment: 'boot', panel: true, live: true },
    })
    expect(w.get('.m-terminal__comment').text()).toBe('// boot')
    expect(w.get('.m-terminal__line').text()).toBe('> waiting for qemu')
    expect(w.get('.m-terminal__line').attributes('aria-live')).toBe('polite')
    expect(w.classes()).toContain('m-terminal--panel')
    expect(w.find('.m-terminal__cursor').exists()).toBe(true)
  })
})
