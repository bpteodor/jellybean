import { describe, expect, it, vi, beforeEach } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'

const commands = vi.hoisted(() => ({
  listVms: vi.fn(),
  vmDrives: vi.fn(),
  showVmInFinder: vi.fn(),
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

describe('LibraryDebugView', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    Object.values(commands).forEach((c) => c.mockReset())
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
})
