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
}))
const save = vi.hoisted(() => vi.fn())
vi.mock('@tauri-apps/plugin-dialog', () => ({ save, open: vi.fn() }))
vi.mock('../bindings', () => ({ commands, events: {} }))

import ConsoleToolbar from '../components/console/ConsoleToolbar.vue'
import { powerMenuItems, screenshotName } from '../components/console/consoleToolbar'
import { useConsoleStore } from '../stores/console'
import { useToastsStore } from '../stores/toasts'
import type { RunState } from '../stores/vms'

function mountBar(state: RunState = 'running', screen = true) {
  return mount(ConsoleToolbar, {
    props: { vmId: 'a', name: 'Alpine', state, screen },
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

  it('shows the guest resolution when known', async () => {
    const w = mountBar()
    expect(w.find('[data-test="resolution"]').exists()).toBe(false)
    await w.setProps({ resolution: '1280×720' })
    expect(w.find('[data-test="resolution"]').text()).toBe('1280×720')
    w.unmount()
  })

  it('opens the settings window', async () => {
    const w = mountBar()
    await w.find('[data-test="console-settings"]').trigger('click')
    expect(commands.openVmSettings).toHaveBeenCalledWith('a')
    w.unmount()
  })

  it('names screenshots after the VM and time', () => {
    expect(screenshotName('Deb/ian: 12', new Date(2026, 11, 3, 9, 5, 7))).toBe(
      'Deb-ian- 12 2026-12-03 at 09.05.07.png',
    )
  })
})
