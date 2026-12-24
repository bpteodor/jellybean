import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { enableAutoUnmount, flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import type { VmnetServiceStatus_Serialize } from '../bindings'

const m = vi.hoisted(() => ({
  vmnetStatus: vi.fn(),
  vmnetApply: vi.fn(),
  vmnetUninstall: vi.fn(),
  vmnetInstallBinary: vi.fn(),
  hostInfo: vi.fn(),
}))
vi.mock('../bindings', () => ({ commands: m, events: {} }))

import NetworkPrefs from '../components/prefs/NetworkPrefs.vue'
import { installedDesired, networkRows, sameDesired, useNetworkStore } from '../stores/network'

enableAutoUnmount(afterEach)

const wifi = { device: 'en0', name: 'Wi-Fi', ipv4: '10.1.1.120', bridgeable: true }
const eth = { device: 'en3', name: 'Ethernet Adapter (en3)', ipv4: null, bridgeable: false }

function status(over: Partial<VmnetServiceStatus_Serialize> = {}): VmnetServiceStatus_Serialize {
  return {
    supported: true,
    daemons: [],
    installed_version: null,
    homebrew_binary: '/opt/homebrew/Cellar/socket_vmnet/1.2.2/bin/socket_vmnet',
    homebrew_version: '1.2.2',
    brew: '/opt/homebrew/bin/brew',
    interfaces: [wifi, eth],
    ...over,
  }
}

const daemon = (iface: string | null, running = true) => ({
  label: iface ? `dev.jellybean.vmnet.bridged.${iface}` : 'dev.jellybean.vmnet.shared',
  interface: iface,
  socket: '/var/run/x',
  running,
})

const q = (sel: string) => document.querySelector(sel) as HTMLElement
const toggle = (key: string) =>
  q(`[data-test="vmnet-row-${key}"] [role="switch"]`) as HTMLButtonElement

async function mountPrefs() {
  const w = mount(NetworkPrefs, { attachTo: document.body })
  await flushPromises()
  return w
}

beforeEach(() => {
  setActivePinia(createPinia())
  vi.clearAllMocks()
  m.hostInfo.mockResolvedValue({ resources: { cpu_count: 8, memory_mib: 16384 } })
})

describe('network rows', () => {
  it('lists Shared, the interfaces and bridged networks whose interface is gone', () => {
    const rows = networkRows(status({ daemons: [daemon(null), daemon('en5', false)] }))
    expect(rows.map((r) => [r.key, r.title, r.installed, r.running, r.available])).toEqual([
      ['shared', 'Shared network', true, true, true],
      ['en0', 'Bridged to Wi-Fi (en0)', false, false, true],
      ['en3', 'Bridged to Ethernet Adapter (en3)', false, false, false],
      ['en5', 'Bridged to en5', true, false, true],
    ])
    expect(rows[1].detail).toContain('10.1.1.120')
    expect(rows[2].detail).toBe('Not connected.')
  })

  it('compares wishes regardless of order', () => {
    const s = status({ daemons: [daemon('en1'), daemon(null), daemon('en0')] })
    expect(installedDesired(s)).toEqual({ shared: true, bridged: ['en0', 'en1'] })
    expect(sameDesired({ shared: true, bridged: ['en1', 'en0'] }, installedDesired(s))).toBe(true)
    expect(sameDesired({ shared: false, bridged: ['en0', 'en1'] }, installedDesired(s))).toBe(false)
  })
})

describe('Preferences → Network', () => {
  it('applies every switched network with one password dialog', async () => {
    m.vmnetStatus.mockResolvedValue(status())
    m.vmnetApply.mockImplementation(async () => ({
      cancelled: false,
      status: status({ installed_version: '1.2.2', daemons: [daemon(null), daemon('en0')] }),
    }))
    await mountPrefs()
    expect(q('[data-test="vmnet-binary"]').textContent).toContain('1.2.2 found in Homebrew')
    // An interface vmnet can't bridge can't be switched on.
    expect(toggle('en3').disabled).toBe(true)
    expect(q('[data-test="vmnet-apply"]').hasAttribute('disabled')).toBe(true)
    toggle('shared').click()
    toggle('en0').click()
    await flushPromises()
    expect(q('[data-test="vmnet-apply"]').hasAttribute('disabled')).toBe(false)
    q('[data-test="vmnet-apply"]').click()
    await flushPromises()
    expect(m.vmnetApply).toHaveBeenCalledTimes(1)
    expect(m.vmnetApply).toHaveBeenCalledWith({ shared: true, bridged: ['en0'] })
    // Now installed: the switches match, both run, and VM settings get fresh host info.
    expect(q('[data-test="vmnet-row-en0"]').textContent).toContain('Running')
    expect(q('[data-test="vmnet-apply"]').hasAttribute('disabled')).toBe(true)
    expect(m.hostInfo).toHaveBeenCalled()
    expect(q('[data-test="vmnet-remove"]')).not.toBeNull()
  })

  it('says so when the password dialog is cancelled', async () => {
    m.vmnetStatus.mockResolvedValue(status())
    m.vmnetApply.mockResolvedValue({ cancelled: true, status: status() })
    await mountPrefs()
    toggle('shared').click()
    await flushPromises()
    q('[data-test="vmnet-apply"]').click()
    await flushPromises()
    expect(q('[data-test="vmnet-notice"]').textContent).toContain('Cancelled')
    expect(q('[data-test="vmnet-error"]')).toBeNull()
    expect(m.hostInfo).not.toHaveBeenCalled()
  })

  it('installs socket_vmnet with Homebrew when it is missing', async () => {
    m.vmnetStatus.mockResolvedValue(status({ homebrew_binary: null, homebrew_version: null }))
    m.vmnetInstallBinary.mockResolvedValue(status())
    await mountPrefs()
    expect(toggle('shared').disabled).toBe(true)
    q('[data-test="vmnet-install"]').click()
    await flushPromises()
    expect(m.vmnetInstallBinary).toHaveBeenCalled()
    expect(q('[data-test="vmnet-install"]')).toBeNull()
    expect(toggle('shared').disabled).toBe(false)
  })

  it('shows errors and removes everything after confirming', async () => {
    m.vmnetStatus.mockResolvedValue(status({ installed_version: '1.2.2', daemons: [daemon(null)] }))
    m.vmnetApply.mockRejectedValueOnce({ kind: 'Qemu', message: 'launchd did not start it' })
    await mountPrefs()
    toggle('en0').click()
    await flushPromises()
    q('[data-test="vmnet-apply"]').click()
    await flushPromises()
    expect(q('[data-test="vmnet-error"]').textContent).toContain('launchd did not start it')

    m.vmnetApply.mockResolvedValueOnce({ cancelled: false, status: status() })
    q('[data-test="vmnet-remove"]').click()
    await flushPromises()
    const confirm = [...document.querySelectorAll('button')].find(
      (b) => b.textContent?.trim() === 'Remove',
    )!
    confirm.click()
    await flushPromises()
    expect(m.vmnetApply).toHaveBeenLastCalledWith({ shared: false, bridged: [] })
    expect(useNetworkStore().status!.daemons).toEqual([])
  })

  it('explains that vmnet needs macOS', async () => {
    m.vmnetStatus.mockResolvedValue(status({ supported: false }))
    await mountPrefs()
    expect(q('[data-test="vmnet-unsupported"]')).not.toBeNull()
    expect(q('[data-test="vmnet-rows"]')).toBeNull()
  })
})
