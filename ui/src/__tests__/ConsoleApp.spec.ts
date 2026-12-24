import { beforeEach, describe, expect, it, vi } from 'vitest'
import { a11yViolations } from './a11y'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'

const commands = vi.hoisted(() => ({
  listVms: vi.fn(),
  vmDrives: vi.fn().mockResolvedValue([]),
  getVmStates: vi.fn().mockResolvedValue([]),
  startVm: vi.fn().mockResolvedValue(null),
  shutdownVm: vi.fn().mockResolvedValue('stopped'),
  consoleAccess: vi.fn().mockResolvedValue(null),
}))
const noop = vi.hoisted(() => ({ listen: vi.fn().mockResolvedValue(() => {}) }))
const win = vi.hoisted(() => ({
  setTitle: vi.fn().mockResolvedValue(undefined),
  destroy: vi.fn().mockResolvedValue(undefined),
  close: null as null | ((e: { preventDefault: () => void }) => void),
  onCloseRequested: vi.fn(),
}))
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => win }))
vi.mock('../components/console/SerialTerminal.vue', () => ({
  default: {
    name: 'SerialTerminal',
    props: ['vmId'],
    template: '<div data-test="serial-terminal" />',
    methods: { focus() {} },
  },
}))
const rfbUrls = vi.hoisted(() => [] as string[])
vi.mock('@novnc/novnc', () => ({
  default: class extends EventTarget {
    constructor(_t: HTMLElement, url: string) {
      super()
      rfbUrls.push(url)
    }
    disconnect() {}
    focus() {}
    sendKey() {}
  },
}))
vi.mock('../bindings', () => ({
  commands,
  events: {
    vmState: noop,
    vmSerial: noop,
    opProgress: noop,
    libraryChanged: noop,
    vmThumbnail: noop,
    vmMedia: noop,
  },
}))

import ConsoleApp from '../ConsoleApp.vue'
import { consoleVmIdOf } from '../platform'
import { useVmsStore } from '../stores/vms'

function entry(arch = 'x86_64', vnc = true) {
  return {
    path: '/l/a',
    folder_name: 'Alpine',
    error: null,
    last_used: null,
    config: {
      schema_version: 1,
      id: 'a',
      name: 'Alpine',
      arch,
      os: 'linux',
      notes: '',
      icon: null,
      system: {
        machine: '',
        cpu_model: 'max',
        cores: 2,
        memory_mib: 2048,
        firmware: 'uefi',
        accel_pref: 'auto',
      },
      drives: [],
      display: { device: 'virtio-vga', vnc },
      networks: [
        {
          mode: 'user',
          nic_model: 'virtio-net-pci',
          mac: '52:54:00:00:00:01',
          port_forwards: [],
        },
      ],
      shared_dirs: [],
    },
  }
}

async function mountConsole() {
  const w = mount(ConsoleApp, { props: { vmId: 'a' } })
  await flushPromises()
  return w
}

describe('console window', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    commands.listVms.mockResolvedValue([entry()])
    commands.startVm.mockClear()
    win.setTitle.mockClear()
    win.destroy.mockClear()
    commands.shutdownVm.mockClear()
    win.onCloseRequested.mockImplementation(async (h) => {
      win.close = h
      return () => {}
    })
  })

  it('has no axe violations, stopped and with the terminal', async () => {
    const found: string[] = []
    const stopped = mount(ConsoleApp, { props: { vmId: 'a' }, attachTo: document.body })
    await flushPromises()
    found.push(...(await a11yViolations(stopped.element)).map((v) => `stopped: ${v}`))
    stopped.unmount()
    commands.listVms.mockResolvedValue([entry('x86_64', false)])
    setActivePinia(createPinia())
    const term = mount(ConsoleApp, { props: { vmId: 'a' }, attachTo: document.body })
    await flushPromises()
    found.push(...(await a11yViolations(term.element)).map((v) => `terminal: ${v}`))
    term.unmount()
    expect(found).toEqual([])
  })

  it('reads its VM from the window label', () => {
    expect(consoleVmIdOf('console-1234')).toBe('1234')
    expect(consoleVmIdOf('console-')).toBeNull()
    expect(consoleVmIdOf('settings-1234')).toBeNull()
    expect(consoleVmIdOf('main')).toBeNull()
  })

  it('titles the window and tints the bar by architecture', async () => {
    const w = await mountConsole()
    expect(w.find('[data-test="console-name"]').text()).toBe('Alpine')
    expect(w.classes()).toContain('console--x86')
    expect(win.setTitle).toHaveBeenCalledWith('Alpine — Jellybean')
    expect(document.title).toBe('Alpine — Jellybean')

    setActivePinia(createPinia())
    commands.listVms.mockResolvedValue([entry('aarch64')])
    const arm = await mountConsole()
    expect(arm.classes()).toContain('console--arm')
  })

  it('offers Start while the VM is stopped', async () => {
    const w = await mountConsole()
    expect(w.find('[data-test="console-stopped"]').text()).toContain('Alpine is stopped.')
    await w.find('[data-test="console-start"]').trigger('click')
    expect(commands.startVm).toHaveBeenCalledWith('a')
  })

  it('opens the terminal for a VM without a screen', async () => {
    commands.listVms.mockResolvedValue([entry('x86_64', false)])
    const w = await mountConsole()
    useVmsStore().applyState({ id: 'a', state: { state: 'running' }, accel: null })
    await flushPromises()
    expect(w.find('[data-test="serial-terminal"]').isVisible()).toBe(true)
    expect(w.find('[data-test="tab-terminal"]').attributes('aria-selected')).toBe('true')
    await w.find('[data-test="tab-screen"]').trigger('click')
    expect(w.find('[data-test="console-headless"]').isVisible()).toBe(true)
    // The terminal stays attached in the background.
    expect(w.find('[data-test="serial-terminal"]').exists()).toBe(true)
    expect(w.find('[data-test="console-state"]').text()).toBe('Running')
  })

  it('waits for the screen of a running VM, then connects to it', async () => {
    vi.useFakeTimers()
    rfbUrls.length = 0
    commands.consoleAccess.mockReset().mockResolvedValueOnce(null)
    commands.consoleAccess.mockResolvedValue({ websocket: 5701, password: 'pw123456' })
    const w = await mountConsole()
    useVmsStore().applyState({ id: 'a', state: { state: 'running' }, accel: null })
    await flushPromises()
    expect(commands.consoleAccess).toHaveBeenCalledWith('a')
    expect(w.find('[data-test="console-waiting"]').exists()).toBe(true)
    vi.advanceTimersByTime(500)
    await flushPromises()
    expect(w.find('[data-test="vnc"]').exists()).toBe(true)
    expect(rfbUrls).toEqual(['ws://127.0.0.1:5701'])
    // Stopped: the screen goes away.
    useVmsStore().applyState({ id: 'a', state: { state: 'stopped' }, accel: null })
    await flushPromises()
    expect(w.find('[data-test="vnc"]').exists()).toBe(false)
    expect(w.find('[data-test="console-stopped"]').exists()).toBe(true)
    vi.useRealTimers()
  })

  it("closes a stopped VM's console without asking", async () => {
    await mountConsole()
    const event = { preventDefault: vi.fn() }
    win.close!(event)
    expect(event.preventDefault).not.toHaveBeenCalled()
  })

  it('asks before closing the console of a running VM', async () => {
    const w = mount(ConsoleApp, { props: { vmId: 'a' }, attachTo: document.body })
    await flushPromises()
    useVmsStore().applyState({ id: 'a', state: { state: 'running' }, accel: null })
    await flushPromises()
    const event = { preventDefault: vi.fn() }
    win.close!(event)
    await flushPromises()
    expect(event.preventDefault).toHaveBeenCalled()
    expect(document.body.textContent).toContain('Keep Alpine running?')
    ;(document.querySelector('[data-test="close-keep"]') as HTMLElement).click()
    await flushPromises()
    expect(win.destroy).toHaveBeenCalledTimes(1)
    expect(commands.shutdownVm).not.toHaveBeenCalled()
    // Asked again (the window is still there in the test): Shut Down this time.
    win.close!({ preventDefault: vi.fn() })
    w.vm.$data.closing = false
    win.close!({ preventDefault: vi.fn() })
    await flushPromises()
    ;(document.querySelector('[data-test="close-shutdown"]') as HTMLElement).click()
    await flushPromises()
    expect(commands.shutdownVm).toHaveBeenCalledWith('a', null)
    expect(win.destroy).toHaveBeenCalledTimes(2)
    w.unmount()
  })

  it('shows a missing VM', async () => {
    commands.listVms.mockResolvedValue([])
    const w = await mountConsole()
    expect(w.find('[data-test="console-missing"]').exists()).toBe(true)
  })
})
