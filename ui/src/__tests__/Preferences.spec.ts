import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { a11yViolations } from './a11y'
import { enableAutoUnmount, flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import type { Preferences_Serialize } from '../bindings'

const m = vi.hoisted(() => ({
  getPreferences: vi.fn(),
  setPreferences: vi.fn(),
  defaultLibraryDir: vi.fn(),
  planLibraryMove: vi.fn(),
  moveLibrary: vi.fn(),
  listVms: vi.fn(),
  vmDrives: vi.fn(),
  hostInfo: vi.fn(),
  dialogOpen: vi.fn(),
}))
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: m.dialogOpen }))
vi.mock('../bindings', () => ({
  commands: {
    getPreferences: m.getPreferences,
    setPreferences: m.setPreferences,
    defaultLibraryDir: m.defaultLibraryDir,
    planLibraryMove: m.planLibraryMove,
    moveLibrary: m.moveLibrary,
    listVms: m.listVms,
    vmDrives: m.vmDrives,
    hostInfo: m.hostInfo,
  },
  events: {
    preferencesChanged: { listen: vi.fn().mockResolvedValue(() => {}) },
  },
}))

import PreferencesDialog from '../components/prefs/PreferencesDialog.vue'
import { applyTheme, usePrefsStore } from '../stores/prefs'
import { useVmsStore } from '../stores/vms'

enableAutoUnmount(afterEach)

const DEFAULT_LIB = '/Users/me/Library/Application Support/Jellybean/VMs'
const base: Preferences_Serialize = {
  qemu_dir: null,
  library_dir: null,
  default_cores: null,
  default_memory_mib: null,
  theme: 'system',
  on_quit: 'ask',
  shutdown_timeout_secs: 60,
  keep_logs: 5,
  external_vms: [],
}

const host = {
  qemu_found: true,
  version: { major: 11, minor: 2, patch: 0 },
  version_supported: true,
  binaries: {
    aarch64: '/q/qemu-system-aarch64',
    x86_64: '/q/qemu-system-x86_64',
    img: '/q/qemu-img',
  },
  resources: { cpu_count: 10, memory_mib: 32768 },
}

const q = (sel: string) => document.querySelector(sel) as HTMLElement
const qa = (sel: string) => [...document.querySelectorAll(sel)] as HTMLElement[]
const button = (text: string) => qa('button').find((b) => b.textContent?.trim() === text)!

async function openDialog(prefs: Partial<Preferences_Serialize> = {}) {
  m.getPreferences.mockResolvedValue({ ...base, ...prefs })
  const wrapper = mount(PreferencesDialog, { props: { open: false }, attachTo: document.body })
  await wrapper.setProps({ open: true })
  await flushPromises()
  return wrapper
}

async function showTab(label: string) {
  qa('[role="tab"]')
    .find((t) => t.textContent?.trim() === label)!
    .click()
  await flushPromises()
}

beforeEach(() => {
  setActivePinia(createPinia())
  vi.clearAllMocks()
  vi.useRealTimers()
  m.defaultLibraryDir.mockResolvedValue(DEFAULT_LIB)
  m.setPreferences.mockImplementation(async (p: Preferences_Serialize) => p)
  m.hostInfo.mockResolvedValue(host)
  m.listVms.mockResolvedValue([])
  delete document.documentElement.dataset.theme
})

describe('applyTheme', () => {
  it('forces light or dark and follows macOS for system', () => {
    applyTheme('dark')
    expect(document.documentElement.dataset.theme).toBe('dark')
    applyTheme('system')
    expect(document.documentElement.dataset.theme).toBeUndefined()
  })
})

describe('Preferences', () => {
  it('saves the theme at once and applies it', async () => {
    await openDialog()
    expect(q('[role="dialog"]').textContent).toContain('Preferences')
    const select = q('[data-test="pref-theme"] select') as HTMLSelectElement
    select.value = '2'
    select.dispatchEvent(new Event('change'))
    await flushPromises()
    expect(m.setPreferences).toHaveBeenCalledWith({ ...base, theme: 'dark' })
    expect(document.documentElement.dataset.theme).toBe('dark')
  })

  it('turns custom defaults for new VMs on and off', async () => {
    await openDialog()
    expect(q('[data-test="pref-cores"]')).toBeNull()
    q('[data-test="pref-custom-defaults"] button, [data-test="pref-custom-defaults"]').click()
    await flushPromises()
    expect(m.setPreferences).toHaveBeenLastCalledWith({
      ...base,
      default_cores: 2,
      default_memory_mib: 2048,
    })
    expect(q('[data-test="pref-cores"]')).not.toBeNull()
    expect(q('[data-test="pref-memory"]')).not.toBeNull()
  })

  it('shows a save error', async () => {
    await openDialog()
    m.setPreferences.mockRejectedValue({ kind: 'InvalidConfig', message: 'Nope.' })
    const select = q('[data-test="pref-theme"] select') as HTMLSelectElement
    select.value = '1'
    select.dispatchEvent(new Event('change'))
    await flushPromises()
    expect(q('[role="dialog"] [role="alert"]').textContent).toContain('Nope.')
  })

  it('saves what quitting does, the shutdown timeout and log retention', async () => {
    await openDialog()
    await showTab('Behaviour')
    const select = q('[data-test="pref-on-quit"] select') as HTMLSelectElement
    select.value = '2'
    select.dispatchEvent(new Event('change'))
    await flushPromises()
    expect(m.setPreferences).toHaveBeenLastCalledWith({ ...base, on_quit: 'keep_running' })
    expect(q('[role="dialog"]').textContent).toContain('reconnects')

    vi.useFakeTimers()
    const timeout = q('[data-test="pref-timeout"] input') as HTMLInputElement
    timeout.value = '2'
    timeout.dispatchEvent(new Event('input'))
    await vi.advanceTimersByTimeAsync(600)
    expect(q('[data-test="pref-timeout"]').textContent).toContain('Between 5 and 600 seconds.')
    expect(m.setPreferences).toHaveBeenCalledTimes(1)
    timeout.value = '30'
    timeout.dispatchEvent(new Event('input'))
    const logs = q('[data-test="pref-keep-logs"] input') as HTMLInputElement
    logs.value = '12'
    logs.dispatchEvent(new Event('input'))
    await vi.advanceTimersByTimeAsync(600)
    vi.useRealTimers()
    await flushPromises()
    expect(m.setPreferences).toHaveBeenLastCalledWith({
      ...base,
      on_quit: 'keep_running',
      shutdown_timeout_secs: 30,
      keep_logs: 12,
    })
  })

  it('moves the library after confirming, with what will happen', async () => {
    await openDialog()
    await showTab('Library')
    expect(q('[data-test="library-path"]').textContent).toContain(DEFAULT_LIB)
    expect(q('[data-test="library-path"]').textContent).toContain('Default')
    m.dialogOpen.mockResolvedValue('/Volumes/Big/VMs')
    m.planLibraryMove.mockResolvedValue({ vms: 2, bytes: 3 * 2 ** 30, same_volume: false })
    m.moveLibrary.mockResolvedValue({ ...base, library_dir: '/Volumes/Big/VMs' })
    q('[data-test="library-move"]').click()
    await flushPromises()
    expect(m.planLibraryMove).toHaveBeenCalledWith('/Volumes/Big/VMs')
    const text = qa('[role="dialog"]').at(-1)!.textContent!
    expect(text).toContain('2 VMs')
    expect(text).toContain('/Volumes/Big/VMs')
    expect(text).toContain('another disk')
    button('Move').click()
    await flushPromises()
    expect(m.moveLibrary).toHaveBeenCalledWith(expect.any(String), '/Volumes/Big/VMs')
    expect(m.listVms).toHaveBeenCalled()
    expect(q('[data-test="library-path"]').textContent).toContain('/Volumes/Big/VMs')
    expect(q('[data-test="library-path"]').textContent).not.toContain('Default')
    expect(q('[data-test="library-default"]')).not.toBeNull()
  })

  it('explains why a move is refused, and blocks it while VMs run', async () => {
    await openDialog()
    await showTab('Library')
    m.dialogOpen.mockResolvedValue('/Users/me/Library/Application Support/Jellybean/VMs/x')
    m.planLibraryMove.mockRejectedValue({
      kind: 'InvalidConfig',
      message: "The library can't move into a folder inside itself.",
    })
    q('[data-test="library-move"]').click()
    await flushPromises()
    expect(q('[data-test="library-error"]').textContent).toContain('inside itself')

    const vms = useVmsStore()
    vms.vms = [
      { path: '/x', folder_name: 'A', config: { id: 'a' }, error: null, last_used: null },
    ] as never
    vms.applyState({ id: 'a', state: { state: 'running' } as never, accel: null })
    await flushPromises()
    expect(q('[data-test="library-move"]').hasAttribute('disabled')).toBe(true)
    expect(q('[data-test="library-blocked"]').textContent).toContain('A VM is running')
  })

  it('picks a QEMU folder and detects again', async () => {
    await openDialog()
    await showTab('QEMU')
    expect(q('[data-test="qemu-dir"]').textContent).toContain('Automatic')
    expect(q('[data-test="qemu-found"]').textContent).toContain('11.2.0')
    m.dialogOpen.mockResolvedValue('/opt/qemu/bin')
    m.hostInfo.mockClear()
    q('[data-test="qemu-choose"]').click()
    await flushPromises()
    expect(m.setPreferences).toHaveBeenCalledWith({ ...base, qemu_dir: '/opt/qemu/bin' })
    expect(m.hostInfo).toHaveBeenCalledTimes(1)
    expect(q('[data-test="qemu-dir"]').textContent).toContain('/opt/qemu/bin')
    q('[data-test="qemu-auto"]').click()
    await flushPromises()
    expect(m.setPreferences).toHaveBeenLastCalledWith({ ...base, qemu_dir: null })
  })

  it('keeps the store in step with other windows', async () => {
    const prefs = usePrefsStore()
    m.getPreferences.mockResolvedValue({ ...base, theme: 'light' })
    await prefs.init()
    expect(prefs.theme).toBe('light')
    expect(document.documentElement.dataset.theme).toBe('light')
    expect(prefs.libraryDir).toBe(DEFAULT_LIB)
    expect(prefs.usesDefaultLibrary).toBe(true)
  })
})

describe('Preferences accessibility', () => {
  it('has no axe violations on any tab', async () => {
    await openDialog()
    const found: string[] = []
    for (const tab of qa('[role="tab"]')) {
      const label = tab.textContent?.trim() ?? ''
      await showTab(label)
      for (const v of await a11yViolations()) found.push(`${label}: ${v}`)
    }
    expect(found).toEqual([])
  })
})
