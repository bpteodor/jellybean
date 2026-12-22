import { describe, expect, it, vi, beforeEach } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'

const commands = vi.hoisted(() => ({
  listVms: vi.fn(),
  vmDrives: vi.fn(),
  showVmInFinder: vi.fn(),
  vmPreset: vi.fn(),
  createVm: vi.fn(),
  updateVm: vi.fn(),
  renameVm: vi.fn(),
  deleteVm: vi.fn(),
}))
vi.mock('../bindings', () => ({ commands }))

import LibraryDebugView from '../views/LibraryDebugView.vue'

function vm(name: string, arch: 'aarch64' | 'x86_64', id: string) {
  return {
    path: `/lib/${name}.matryoshka`,
    folder_name: name,
    error: null,
    config: {
      schema_version: 1,
      id,
      name,
      arch,
      os: 'linux',
      notes: '',
      icon: null,
      system: {
        machine: 'virt',
        cpu_model: 'max',
        cores: 2,
        memory_mib: 2048,
        firmware: 'uefi',
        accel_pref: 'auto',
      },
      drives: [],
      display: { device: 'virtio-gpu-pci', vnc: true },
      network: {
        mode: 'user',
        nic_model: 'virtio-net-pci',
        mac: '52:54:00:00:00:01',
        port_forwards: [],
      },
      shared_dirs: [],
    },
  }
}

function preset(arch: 'aarch64' | 'x86_64', os: string, cores: number, disk: number) {
  const config = vm(os === 'windows' ? 'Windows x86' : 'Linux ARM', arch, 'preset-id').config
  return { config: { ...config, os, system: { ...config.system, cores } }, disk_gib: disk }
}

describe('LibraryDebugView', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    Object.values(commands).forEach((c) => c.mockReset())
    commands.vmPreset.mockImplementation(async (arch: 'aarch64' | 'x86_64', os: string) =>
      os === 'windows' ? preset(arch, os, 4, 64) : preset(arch, os, 2, 32),
    )
    commands.vmDrives.mockResolvedValue([])
  })

  it('lists VMs with their disk size and broken bundles', async () => {
    commands.listVms.mockResolvedValue([
      vm('Debian', 'aarch64', 'id-1'),
      {
        path: '/lib/Bad.matryoshka',
        folder_name: 'Bad',
        config: null,
        error: 'vm.toml is missing',
      },
    ])
    commands.vmDrives.mockResolvedValue([
      {
        drive_id: 'disk0',
        kind: 'disk',
        path: '/x',
        error: null,
        info: { format: 'qcow2', virtual_size: 32 * 1024 ** 3, actual_size: 1, backing_file: null },
      },
    ])
    const wrapper = mount(LibraryDebugView)
    await flushPromises()
    const row = wrapper.get('[data-test="vm-Debian"]')
    expect(row.text()).toContain('ARM (AArch64)')
    expect(row.text()).toContain('2 GB')
    expect(row.text()).toContain('32 GB')
    expect(wrapper.get('[data-test="broken"]').text()).toContain('vm.toml is missing')
    expect(commands.vmDrives).toHaveBeenCalledWith('id-1')
  })

  it('shows an empty state and reveals bundles in Finder', async () => {
    commands.listVms.mockResolvedValue([])
    const wrapper = mount(LibraryDebugView)
    await flushPromises()
    expect(wrapper.find('[data-test="empty"]').exists()).toBe(true)

    commands.listVms.mockResolvedValue([vm('Win', 'x86_64', 'id-2')])
    commands.vmDrives.mockResolvedValue([])
    commands.showVmInFinder.mockRejectedValue({ kind: 'NotFound', message: 'No VM with id id-2.' })
    await wrapper.get('[data-test="refresh"]').trigger('click')
    await flushPromises()
    expect(wrapper.get('[data-test="vm-Win"]').text()).toContain('—')
    await wrapper.get('[data-test="reveal"]').trigger('click')
    await flushPromises()
    expect(commands.showVmInFinder).toHaveBeenCalledWith('id-2')
    expect(wrapper.get('[data-test="action-error"]').text()).toContain('No VM with id')
  })

  it('creates a VM from the preset with the form values', async () => {
    commands.listVms.mockResolvedValue([])
    const wrapper = mount(LibraryDebugView)
    await flushPromises()
    expect(commands.vmPreset).toHaveBeenCalledWith('aarch64', 'linux')

    await wrapper.get('[data-test="arch"]').setValue('x86_64')
    await wrapper.get('[data-test="os"]').setValue('windows')
    await flushPromises()
    expect(commands.vmPreset).toHaveBeenLastCalledWith('x86_64', 'windows')
    expect((wrapper.get('[data-test="cores"]').element as HTMLInputElement).value).toBe('4')
    expect((wrapper.get('[data-test="disk"]').element as HTMLInputElement).value).toBe('64')

    await wrapper.get('[data-test="name"]').setValue('Win 11')
    await wrapper.get('[data-test="memory"]').setValue('8192')
    commands.createVm.mockResolvedValue(vm('Win 11', 'x86_64', 'new-id'))
    commands.listVms.mockResolvedValue([vm('Win 11', 'x86_64', 'new-id')])
    await wrapper.get('[data-test="create-form"]').trigger('submit')
    await flushPromises()

    const [config, newDisk] = commands.createVm.mock.calls[0]
    expect(config.name).toBe('Win 11')
    expect(config.os).toBe('windows')
    expect(config.system).toMatchObject({ cores: 4, memory_mib: 8192 })
    expect(newDisk).toEqual({ size_gib: 64 })
    expect(wrapper.find('[data-test="vm-Win 11"]').exists()).toBe(true)
  })

  it('creates without a disk when the size is 0 and shows errors', async () => {
    commands.listVms.mockResolvedValue([])
    const wrapper = mount(LibraryDebugView)
    await flushPromises()
    await wrapper.get('[data-test="disk"]').setValue('0')
    commands.createVm.mockRejectedValue({ kind: 'InvalidConfig', message: 'Too many cores.' })
    await wrapper.get('[data-test="create-form"]').trigger('submit')
    await flushPromises()
    expect(commands.createVm.mock.calls[0][1]).toBeNull()
    expect(wrapper.get('[data-test="create-error"]').text()).toBe('Too many cores.')
  })

  it('edits cores and memory inline and renames', async () => {
    const debian = vm('Debian', 'aarch64', 'id-1')
    commands.listVms.mockResolvedValue([debian])
    const wrapper = mount(LibraryDebugView)
    await flushPromises()
    await wrapper.get('[data-test="edit"]').trigger('click')
    await wrapper.get('[data-test="edit-cores"]').setValue('4')
    await wrapper.get('[data-test="edit-memory"]').setValue('4096')
    await wrapper.get('[data-test="edit-name"]').setValue('Debian 13')

    const updated = vm('Debian', 'aarch64', 'id-1')
    updated.config.system = { ...updated.config.system, cores: 4, memory_mib: 4096 }
    commands.updateVm.mockResolvedValue(updated)
    const renamed = vm('Debian 13', 'aarch64', 'id-1')
    renamed.config.system = updated.config.system
    commands.renameVm.mockResolvedValue(renamed)
    commands.listVms.mockResolvedValue([renamed])
    await wrapper.get('[data-test="save"]').trigger('click')
    await flushPromises()

    expect(commands.updateVm.mock.calls[0][0].system).toMatchObject({ cores: 4, memory_mib: 4096 })
    expect(commands.renameVm).toHaveBeenCalledWith('id-1', 'Debian 13')
    const row = wrapper.get('[data-test="vm-Debian 13"]')
    expect(row.text()).toContain('4 GB')
  })

  it('keeps the edit open when saving fails', async () => {
    commands.listVms.mockResolvedValue([vm('A', 'aarch64', 'id-a')])
    const wrapper = mount(LibraryDebugView)
    await flushPromises()
    await wrapper.get('[data-test="edit"]').trigger('click')
    await wrapper.get('[data-test="edit-cores"]').setValue('99')
    commands.updateVm.mockRejectedValue({ kind: 'InvalidConfig', message: '99 cores is too many.' })
    await wrapper.get('[data-test="save"]').trigger('click')
    await flushPromises()
    expect(wrapper.find('[data-test="edit-A"]').exists()).toBe(true)
    expect(wrapper.get('[data-test="action-error"]').text()).toContain('99 cores')
    await wrapper.get('[data-test="cancel"]').trigger('click')
    expect(wrapper.find('[data-test="vm-A"]').exists()).toBe(true)
  })

  it('deletes only after confirming', async () => {
    commands.listVms.mockResolvedValue([vm('Old', 'x86_64', 'id-old')])
    const wrapper = mount(LibraryDebugView)
    await flushPromises()
    await wrapper.get('[data-test="delete"]').trigger('click')
    expect(commands.deleteVm).not.toHaveBeenCalled()
    commands.deleteVm.mockResolvedValue(null)
    await wrapper.get('[data-test="confirm-delete"]').trigger('click')
    await flushPromises()
    expect(commands.deleteVm).toHaveBeenCalledWith('id-old')
    expect(wrapper.find('[data-test="vm-Old"]').exists()).toBe(false)
  })
})
