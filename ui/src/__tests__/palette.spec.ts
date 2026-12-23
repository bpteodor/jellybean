import { describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import CommandPalette from '../components/shell/CommandPalette.vue'
import {
  fuzzyScore,
  paletteCommands,
  searchCommands,
  type PaletteActions,
  type PaletteVm,
} from '../palette'

function actions(): PaletteActions {
  return {
    openVm: vi.fn(),
    start: vi.fn(),
    stop: vi.fn(),
    console: vi.fn(),
    settings: vi.fn(),
    newVm: vi.fn(),
    importArchive: vi.fn(),
    addExisting: vi.fn(),
    preferences: vi.fn(),
    aboutHost: vi.fn(),
  }
}

const VMS: PaletteVm[] = [
  { id: 'd', name: 'Debian', state: 'stopped' },
  { id: 'u', name: 'Ubuntu Server', state: 'running' },
]

describe('palette commands', () => {
  it('offers what each VM state allows', () => {
    const ids = paletteCommands(VMS, actions()).map((c) => c.id)
    expect(ids).toEqual(
      expect.arrayContaining([
        'open:d',
        'start:d',
        'settings:d',
        'open:u',
        'stop:u',
        'console:u',
        'new-vm',
        'preferences',
      ]),
    )
    expect(ids).not.toContain('stop:d')
    expect(ids).not.toContain('console:d')
    expect(ids).not.toContain('start:u')
    expect(ids).not.toContain('settings:u')
  })

  it('matches characters in order, preferring word starts and runs', () => {
    expect(fuzzyScore('deb', 'Debian')).not.toBeNull()
    expect(fuzzyScore('sdeb', 'Start Debian')).not.toBeNull()
    expect(fuzzyScore('bt', 'About this Host')).toBeNull()
    expect(fuzzyScore('nbd', 'Debian')).toBeNull()
    expect(fuzzyScore('ubu', 'Ubuntu')!).toBeGreaterThan(fuzzyScore('ubu', 'Start Ubuntu')!)
    expect(fuzzyScore('ser', 'Server')!).toBeGreaterThan(fuzzyScore('ser', 'S E R')!)
    const cmds = paletteCommands(VMS, actions())
    expect(searchCommands(cmds, 'start deb')[0]?.id).toBe('start:d')
    expect(searchCommands(cmds, 'shut ubu')[0]?.id).toBe('stop:u')
    expect(searchCommands(cmds, 'prefs')[0]?.id).toBe('preferences')
    // Keywords count, below label matches.
    expect(searchCommands(cmds, 'boot').map((c) => c.id)).toEqual(['start:d'])
    expect(searchCommands(cmds, 'zzz')).toEqual([])
    expect(searchCommands(cmds, '  ')).toHaveLength(cmds.length)
  })
})

describe('CommandPalette', () => {
  it('filters, moves with the arrow keys and runs with Enter', async () => {
    const act = actions()
    const w = mount(CommandPalette, {
      props: { open: true, commands: paletteCommands(VMS, act) },
      attachTo: document.body,
    })
    await flushPromises()
    const input = document.querySelector('[data-test="palette-input"]') as HTMLInputElement
    expect(document.activeElement).toBe(input)
    expect(document.querySelector('.palette__group')?.textContent?.trim()).toBe('VMs')

    input.value = 'ubuntu'
    input.dispatchEvent(new Event('input'))
    await flushPromises()
    expect(document.querySelector('.palette__group')).toBeNull()
    const labels = [...document.querySelectorAll('.palette__label')].map((e) => e.textContent)
    expect(labels[0]).toBe('Ubuntu Server')
    expect(input.getAttribute('aria-activedescendant')).toContain('open_u')

    input.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true }))
    await flushPromises()
    const second = document.querySelectorAll('[role="option"]')[1]!
    expect(second.getAttribute('aria-selected')).toBe('true')
    const secondId = second.getAttribute('data-test')!.replace('palette-', '')
    input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }))
    await flushPromises()
    expect(w.emitted('update:open')?.[0]).toEqual([false])
    const ran = { 'stop:u': act.stop, 'console:u': act.console }[secondId]
    expect(ran).toHaveBeenCalledWith('u', ...(secondId === 'stop:u' ? ['Ubuntu Server'] : []))
    w.unmount()
  })

  it('runs on click, closes with Esc and says when nothing matches', async () => {
    const act = actions()
    const w = mount(CommandPalette, {
      props: { open: true, commands: paletteCommands(VMS, act) },
      attachTo: document.body,
    })
    await flushPromises()
    ;(document.querySelector('[data-test="palette-new-vm"]') as HTMLElement).click()
    expect(act.newVm).toHaveBeenCalled()

    const input = document.querySelector('[data-test="palette-input"]') as HTMLInputElement
    input.value = 'qqqq'
    input.dispatchEvent(new Event('input'))
    await flushPromises()
    expect(document.querySelector('.palette__empty')?.textContent).toContain('Nothing matches')
    input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))
    expect(w.emitted('update:open')?.at(-1)).toEqual([false])
    w.unmount()
  })
})
