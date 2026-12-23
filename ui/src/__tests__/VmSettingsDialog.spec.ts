import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'

const commands = vi.hoisted(() => ({
  listVms: vi.fn(),
  vmDrives: vi.fn().mockResolvedValue([]),
  updateVm: vi.fn(),
  renameVm: vi.fn(),
}))
vi.mock('../bindings', () => ({ commands }))

import VmSettingsDialog from '../components/settings/VmSettingsDialog.vue'
import { useToastsStore } from '../stores/toasts'
import { useVmsStore } from '../stores/vms'

function config(name = 'Alpine') {
  return {
    schema_version: 1,
    id: 'a',
    name,
    arch: 'x86_64',
    os: 'linux',
    notes: '',
    icon: null,
    system: {
      machine: 'q35',
      cpu_model: 'max',
      cores: 2,
      memory_mib: 2048,
      firmware: 'uefi',
      accel_pref: 'auto',
    },
    drives: [
      { id: 'disk0', kind: 'disk', interface: 'virtio', path: 'disks/disk0.qcow2' },
      { id: 'cd0', kind: 'cdrom', interface: 'sata', path: '/Users/me/alpine.iso' },
    ],
    display: { device: 'virtio-vga', vnc: false },
    network: {
      mode: 'user',
      nic_model: 'virtio-net-pci',
      mac: '52:54:00:12:34:56',
      port_forwards: [],
    },
    shared_dirs: [],
  }
}
const entry = (c = config()) => ({
  path: '/l/a',
  folder_name: c.name,
  error: null,
  last_used: null,
  config: c,
})

const q = (sel: string) => document.querySelector(sel) as HTMLElement
const field = (sel: string) => q(`${sel} input, ${sel} select`) as HTMLInputElement
function setValue(sel: string, value: string) {
  const el = field(sel)
  el.value = value
  el.dispatchEvent(new Event(el.tagName === 'SELECT' ? 'change' : 'input'))
  el.dispatchEvent(new Event('blur'))
}
async function openTab(label: string) {
  const tab = [...document.querySelectorAll('[role="tab"]')].find(
    (t) => t.textContent?.trim() === label,
  )
  ;(tab as HTMLElement).click()
  await flushPromises()
}

async function mountDialog() {
  const store = useVmsStore()
  await store.ensureLoaded()
  const w = mount(VmSettingsDialog, { props: { vmId: 'a' }, attachTo: document.body })
  await flushPromises()
  return { w, store }
}

describe('VmSettingsDialog', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    commands.listVms.mockResolvedValue([entry()])
    commands.updateVm.mockReset()
    commands.renameVm.mockReset()
  })
  afterEach(() => {
    document.body.innerHTML = ''
  })

  it('saves changed hardware and the new name, then closes', async () => {
    commands.updateVm.mockImplementation(async (c) => entry(c))
    commands.renameVm.mockResolvedValue(entry(config('Alpine 2')))
    const { w } = await mountDialog()
    expect(q('[data-test="settings-save"]').hasAttribute('disabled')).toBe(true)

    setValue('[data-test="set-name"]', 'Alpine 2')
    await openTab('System')
    setValue('[data-test="set-cores"]', '4')
    await openTab('Drives')
    q('[data-test="eject-cd0"]').click()
    await flushPromises()
    q('[data-test="settings-save"]').click()
    await flushPromises()

    const saved = commands.updateVm.mock.calls[0]![0]
    expect(saved.system.cores).toBe(4)
    expect(saved.drives[1].path).toBeNull()
    expect(commands.renameVm).toHaveBeenCalledWith('a', 'Alpine 2')
    expect(useToastsStore().items.at(-1)?.title).toBe('Saved the settings of Alpine 2')
    expect(w.emitted('close')).toHaveLength(1)
  })

  it('only renames when only the name changed, and offers BIOS for x86', async () => {
    commands.renameVm.mockResolvedValue(entry(config('Renamed')))
    await mountDialog()
    setValue('[data-test="set-name"]', 'Renamed')
    await openTab('System')
    expect(field('[data-test="set-firmware"]').textContent).toContain('BIOS')
    q('[data-test="settings-save"]').click()
    await flushPromises()
    expect(commands.updateVm).not.toHaveBeenCalled()
    expect(commands.renameVm).toHaveBeenCalledWith('a', 'Renamed')
  })

  it('shows validation errors inline and stays open', async () => {
    commands.updateVm.mockRejectedValue({ kind: 'InvalidConfig', message: 'Too many cores.' })
    const { w } = await mountDialog()
    await openTab('System')
    setValue('[data-test="set-cores"]', '64')
    await flushPromises()
    q('[data-test="settings-save"]').click()
    await flushPromises()
    expect(q('[data-test="settings-error"]').textContent?.trim()).toBe('Too many cores.')
    expect(w.emitted('close')).toBeUndefined()
  })

  it('is not dirty until something changes, on any tab', async () => {
    await mountDialog()
    for (const tab of ['System', 'Drives', 'Display', 'Network']) {
      await openTab(tab)
      expect(q('[data-test="settings-save"]').hasAttribute('disabled')).toBe(true)
    }
  })

  it('is read-only while the VM runs', async () => {
    const { store } = await mountDialog()
    store.applyState({ id: 'a', state: { state: 'running' }, accel: 'tcg' } as never)
    await flushPromises()
    expect(q('[data-test="settings-locked"]').textContent).toContain('Alpine is running')
    expect(field('[data-test="set-name"]').disabled).toBe(true)
    expect(q('[data-test="settings-save"]').hasAttribute('disabled')).toBe(true)
  })
})
