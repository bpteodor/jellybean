import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import AppMark from '../components/art/AppMark.vue'
import DollsIllustration from '../components/art/DollsIllustration.vue'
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

  it('AppMark draws three dolls, with an optional tile', () => {
    const plain = mount(AppMark, { props: { size: 32 } })
    expect(plain.findAll('path')).toHaveLength(3)
    expect(plain.find('rect').exists()).toBe(false)
    expect(
      mount(AppMark, { props: { tile: true } })
        .find('rect')
        .exists(),
    ).toBe(true)
  })

  it('DollsIllustration keeps its aspect ratio', () => {
    const w = mount(DollsIllustration, { props: { width: 240 } })
    expect(w.attributes('height')).toBe('150')
  })
})
