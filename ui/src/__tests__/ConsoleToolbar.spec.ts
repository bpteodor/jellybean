import { beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'

const commands = vi.hoisted(() => ({
  shutdownVm: vi.fn().mockResolvedValue('stopped'),
  resetVm: vi.fn().mockResolvedValue(null),
  killVm: vi.fn().mockResolvedValue(null),
  pauseVm: vi.fn().mockResolvedValue(null),
  resumeVm: vi.fn().mockResolvedValue(null),
  screenshotVm: vi.fn().mockResolvedValue(null),
  openVmSettings: vi.fn().mockResolvedValue(null),
  insertMedia: vi.fn().mockResolvedValue({ path: '/vms/a', config: { id: 'a' } }),
  ejectMedia: vi.fn().mockResolvedValue({ path: '/vms/a', config: { id: 'a' } }),
  vmDrives: vi.fn().mockResolvedValue([]),
}))
const save = vi.hoisted(() => vi.fn())
const open = vi.hoisted(() => vi.fn())
vi.mock('@tauri-apps/plugin-dialog', () => ({ save, open }))
vi.mock('../bindings', () => ({ commands, events: {} }))

import ConsoleToolbar from '../components/console/ConsoleToolbar.vue'
import {
  mediaMenuItems,
  mediaSummary,
  parseMediaAction,
  powerMenuItems,
  screenshotName,
} from '../components/console/consoleToolbar'
import { useConsoleStore } from '../stores/console'
import { useToastsStore } from '../stores/toasts'
import type { RunState } from '../stores/vms'
import type { CdDrive } from '../media'

const cd = (id: string, path: string | null, trayOpen = false): CdDrive => ({
  id,
  path,
  trayOpen,
})

function mountBar(state: RunState = 'running', screen = true, cds: CdDrive[] = []) {
  return mount(ConsoleToolbar, {
    props: { vmId: 'a', name: 'Alpine', state, screen, cds },
    attachTo: document.body,
  })
}
const byTest = (id: string) => document.querySelector(`[data-test="${id}"]`) as HTMLElement

describe('console toolbar', () => {
  beforeEach(() => {
    document.body.innerHTML = ''
    setActivePinia(createPinia())
    useConsoleStore().load('a')
    Object.values(commands).forEach((c) => c.mockClear())
    save.mockReset()
    open.mockReset()
  })

  it('offers each CD drive in the disc menu', () => {
    expect(mediaMenuItems([])).toEqual([])
    const one = mediaMenuItems([cd('cd0', '/Users/me/Downloads/alpine.iso')])
    expect(one.map((i) => [i.id, i.label, !!i.disabled])).toEqual([
      ['insert:cd0', 'Choose Disc Image…', false],
      ['eject:cd0', 'Eject alpine.iso', false],
    ])
    const two = mediaMenuItems([cd('cd0', null), cd('cd1', 'x.iso')])
    expect(two.map((i) => i.label ?? '-')).toEqual([
      'Choose Disc Image (cd0)…',
      'Eject (cd0)',
      '-',
      'Choose Disc Image (cd1)…',
      'Eject x.iso',
    ])
    expect(two[1].disabled).toBe(true)
    expect(parseMediaAction('eject:cd1')).toEqual({ action: 'eject', driveId: 'cd1' })
    expect(parseMediaAction('stop')).toBeNull()
    expect(mediaSummary([])).toBe('')
    expect(mediaSummary([cd('cd0', '/a/x.iso')])).toBe('x.iso')
    expect(mediaSummary([cd('cd0', null, true), cd('cd1', null)])).toBe('Tray open +1')
  })

  it('shows the disc in the drive', async () => {
    const w = mountBar('running', true, [cd('cd0', '/isos/alpine.iso')])
    expect(w.find('[data-test="media-summary"]').text()).toBe('alpine.iso')
    await w.setProps({ cds: [cd('cd0', null)] })
    expect(w.find('[data-test="media-summary"]').text()).toBe('No disc')
    expect(w.find('[data-test="media"]').attributes('aria-label')).toBe('CD/DVD: No disc')
    w.unmount()
  })

  it('inserts a chosen disc and ejects it', async () => {
    const w = mountBar('running', true, [cd('cd0', '/isos/old.iso')])
    open.mockResolvedValueOnce('/isos/new disc.iso')
    await w.find('[data-test="media"]').trigger('click')
    byTest('menu-insert:cd0').click()
    await flushPromises()
    expect(commands.insertMedia).toHaveBeenCalledWith('a', 'cd0', '/isos/new disc.iso')
    expect(useToastsStore().items.at(-1)?.title).toBe('Inserted new disc.iso')

    await w.find('[data-test="media"]').trigger('click')
    byTest('menu-eject:cd0').click()
    await flushPromises()
    expect(commands.ejectMedia).toHaveBeenCalledWith('a', 'cd0')

    // Cancelling the file dialog changes nothing.
    open.mockResolvedValueOnce(null)
    await w.find('[data-test="media"]').trigger('click')
    byTest('menu-insert:cd0').click()
    await flushPromises()
    expect(commands.insertMedia).toHaveBeenCalledTimes(1)
    w.unmount()
  })

  it('has no disc menu without a CD drive', () => {
    const w = mountBar('running', true, [])
    expect(w.find('[data-test="media"]').attributes('disabled')).toBeDefined()
    expect(w.find('[data-test="media-summary"]').exists()).toBe(false)
    w.unmount()
  })

  it('power menu items follow the state', () => {
    const enabled = (s: Parameters<typeof powerMenuItems>[0]) =>
      powerMenuItems(s)
        .filter((i) => !i.separator && !i.disabled)
        .map((i) => i.id)
    expect(enabled('running')).toEqual(['stop', 'reset', 'forceStop'])
    expect(enabled('paused')).toEqual(['stop', 'reset', 'forceStop'])
    expect(enabled('stopping')).toEqual(['forceStop'])
    expect(enabled('stopped')).toEqual([])
  })

  it('shuts down, resets, and force-stops after confirming', async () => {
    const w = mountBar()
    await w.find('[data-test="power"]').trigger('click')
    byTest('menu-stop').click()
    await flushPromises()
    expect(commands.shutdownVm).toHaveBeenCalledWith('a', null)
    await w.find('[data-test="power"]').trigger('click')
    byTest('menu-reset').click()
    await flushPromises()
    expect(commands.resetVm).toHaveBeenCalledWith('a')
    await w.find('[data-test="power"]').trigger('click')
    byTest('menu-forceStop').click()
    await flushPromises()
    expect(commands.killVm).not.toHaveBeenCalled()
    expect(document.body.textContent).toContain('Force stop Alpine?')
    const confirm = [...document.querySelectorAll('button')].find(
      (b) => b.textContent?.trim() === 'Force Stop',
    )
    confirm!.click()
    await flushPromises()
    expect(commands.killVm).toHaveBeenCalledWith('a')
    w.unmount()
  })

  it('pauses a running VM and resumes a paused one', async () => {
    const w = mountBar()
    await w.find('[data-test="pause"]').trigger('click')
    expect(commands.pauseVm).toHaveBeenCalledWith('a')
    await w.setProps({ state: 'paused' })
    await w.find('[data-test="resume"]').trigger('click')
    expect(commands.resumeVm).toHaveBeenCalledWith('a')
    w.unmount()
  })

  it('needs a connected screen for Ctrl+Alt+Del and screenshots', async () => {
    const w = mountBar('running', false)
    expect(w.find('[data-test="ctrl-alt-del"]').attributes('disabled')).toBeDefined()
    expect(w.find('[data-test="screenshot"]').attributes('disabled')).toBeDefined()
    await w.setProps({ screen: true })
    await w.find('[data-test="ctrl-alt-del"]').trigger('click')
    expect(w.emitted('ctrlAltDel')).toHaveLength(1)
    w.unmount()
  })

  it('saves a screenshot where the user picks', async () => {
    save.mockResolvedValueOnce('/Users/me/Desktop/shot.png')
    const w = mountBar()
    await w.find('[data-test="screenshot"]').trigger('click')
    await flushPromises()
    expect(save.mock.calls[0][0].defaultPath).toMatch(
      /^Alpine \d{4}-\d\d-\d\d at \d\d\.\d\d\.\d\d\.png$/,
    )
    expect(commands.screenshotVm).toHaveBeenCalledWith('a', '/Users/me/Desktop/shot.png')
    expect(useToastsStore().items.at(-1)?.title).toBe('Screenshot saved')
    // Cancelled dialog: nothing happens.
    save.mockResolvedValueOnce(null)
    await w.find('[data-test="screenshot"]').trigger('click')
    await flushPromises()
    expect(commands.screenshotVm).toHaveBeenCalledTimes(1)
    w.unmount()
  })

  it('sends a key combination from the menu', async () => {
    const w = mountBar()
    await w.find('[data-test="send-keys"]').trigger('click')
    byTest('menu-ctrl-alt-f2').click()
    await flushPromises()
    const keys = w.emitted('sendKeys')![0][0] as { code: string }[]
    expect(keys.map((k) => k.code)).toEqual(['ControlLeft', 'AltLeft', 'F2'])
    w.unmount()
  })

  it('asks to type the clipboard from the keys menu', async () => {
    const w = mountBar()
    await w.find('[data-test="send-keys"]').trigger('click')
    byTest('menu-type-clipboard').click()
    await flushPromises()
    expect(w.emitted('typeClipboard')).toHaveLength(1)
    expect(w.emitted('sendKeys')).toBeUndefined()
    w.unmount()
  })

  it('shows the guest resolution when known', async () => {
    const w = mountBar()
    expect(w.find('[data-test="resolution"]').exists()).toBe(false)
    await w.setProps({ resolution: '1280×720' })
    expect(w.find('[data-test="resolution"]').text()).toBe('1280×720')
    w.unmount()
  })

  it('opens the settings in the main window', async () => {
    window.history.replaceState({}, '', '/?window=console-a')
    const w = mountBar()
    await w.find('[data-test="console-settings"]').trigger('click')
    expect(commands.openVmSettings).toHaveBeenCalledWith('a')
    w.unmount()
    window.history.replaceState({}, '', '/')
  })

  it('names screenshots after the VM and time', () => {
    expect(screenshotName('Deb/ian: 12', new Date(2026, 11, 3, 9, 5, 7))).toBe(
      'Deb-ian- 12 2026-12-03 at 09.05.07.png',
    )
  })
})
