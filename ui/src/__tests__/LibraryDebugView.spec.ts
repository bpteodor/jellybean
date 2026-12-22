import { describe, expect, it, vi, beforeEach } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia, type Pinia } from 'pinia'

const commands = vi.hoisted(() => ({
  listVms: vi.fn(),
  vmDrives: vi.fn(),
  showVmInFinder: vi.fn(),
  vmPreset: vi.fn(),
  createVm: vi.fn(),
  updateVm: vi.fn(),
  renameVm: vi.fn(),
  deleteVm: vi.fn(),
  importDisk: vi.fn(),
  startVm: vi.fn(),
  pauseVm: vi.fn(),
  resumeVm: vi.fn(),
  shutdownVm: vi.fn(),
  killVm: vi.fn(),
  serialTail: vi.fn(),
  serialUntail: vi.fn(),
}))
vi.mock('../bindings', () => ({
  commands,
  events: {
    opProgress: { listen: vi.fn().mockResolvedValue(() => {}) },
    vmSerial: { listen: vi.fn().mockResolvedValue(() => {}) },
  },
}))
const dialogOpen = vi.hoisted(() => vi.fn())
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: dialogOpen }))

import LibraryDebugView from '../views/LibraryDebugView.vue'
import { useOpsStore } from '../stores/ops'
import { useVmsStore } from '../stores/vms'

function vm(name: string, arch: 'aarch64' | 'x86_64', id: string) {
  return {
    path: `/lib/${name}.jellybean`,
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

let pinia: Pinia
const mountView = () => mount(LibraryDebugView, { global: { plugins: [pinia] } })

describe('LibraryDebugView', () => {
  beforeEach(() => {
    pinia = createPinia()
    setActivePinia(pinia)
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
        path: '/lib/Bad.jellybean',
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
    const wrapper = mountView()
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
    const wrapper = mountView()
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
    const wrapper = mountView()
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
    const wrapper = mountView()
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
    const wrapper = mountView()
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
    const wrapper = mountView()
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
    const wrapper = mountView()
    await flushPromises()
    await wrapper.get('[data-test="delete"]').trigger('click')
    expect(commands.deleteVm).not.toHaveBeenCalled()
    commands.deleteVm.mockResolvedValue(null)
    await wrapper.get('[data-test="confirm-delete"]').trigger('click')
    await flushPromises()
    expect(commands.deleteVm).toHaveBeenCalledWith('id-old')
    expect(wrapper.find('[data-test="vm-Old"]').exists()).toBe(false)
  })

  it('imports a disk with a progress bar fed by op-progress events', async () => {
    const debian = vm('Debian', 'aarch64', 'id-1')
    debian.config.drives = [
      {
        id: 'disk0',
        kind: 'disk',
        interface: 'nvme',
        path: 'disks/disk0.qcow2',
        read_only: false,
        removable: false,
      },
    ] as never
    commands.listVms.mockResolvedValue([debian])
    const wrapper = mountView()
    await flushPromises()

    dialogOpen.mockResolvedValue('/Users/me/Downloads/old.vmdk')
    let finish: (v: unknown) => void = () => {}
    commands.importDisk.mockReturnValue(new Promise((resolve) => (finish = resolve)))
    await wrapper.get('[data-test="import"]').trigger('click')
    await flushPromises()

    const [opId, vmId, source, iface] = commands.importDisk.mock.calls[0]
    expect([vmId, source, iface]).toEqual(['id-1', '/Users/me/Downloads/old.vmdk', 'nvme'])
    const row = wrapper.get('[data-test="import-Debian"]')
    expect(row.text()).toContain('Importing old.vmdk')
    expect(wrapper.get('[data-test="import"]').attributes('disabled')).toBeDefined()

    useOpsStore().progress({ op_id: opId, percent: 37.5 })
    await flushPromises()
    expect(wrapper.get('[role="progressbar"]').attributes('aria-valuenow')).toBe('38')
    expect(wrapper.get('[data-test="import-Debian"]').text()).toContain('37 %')

    commands.vmDrives.mockResolvedValue([
      {
        drive_id: 'disk1',
        kind: 'disk',
        path: '/x',
        error: null,
        info: { format: 'qcow2', virtual_size: 8 * 1024 ** 3, actual_size: 1, backing_file: null },
      },
    ])
    finish(debian)
    await flushPromises()
    expect(wrapper.find('[data-test="import-Debian"]').exists()).toBe(false)
    expect(wrapper.get('[data-test="vm-Debian"]').text()).toContain('8 GB')
  })

  it('does nothing when the file dialog is cancelled and reports import errors', async () => {
    commands.listVms.mockResolvedValue([vm('A', 'x86_64', 'id-a')])
    const wrapper = mountView()
    await flushPromises()
    dialogOpen.mockResolvedValue(null)
    await wrapper.get('[data-test="import"]').trigger('click')
    await flushPromises()
    expect(commands.importDisk).not.toHaveBeenCalled()

    dialogOpen.mockResolvedValue('/tmp/bad.img')
    commands.importDisk.mockRejectedValue({ kind: 'Qemu', message: 'qemu-img convert failed' })
    await wrapper.get('[data-test="import"]').trigger('click')
    await flushPromises()
    expect(commands.importDisk.mock.calls[0][3]).toBe('virtio')
    expect(wrapper.get('[data-test="action-error"]').text()).toContain('convert failed')
    expect(wrapper.find('[data-test="import-A"]').exists()).toBe(false)
  })

  it('submits through the browser like a click, with memory values off the 256 step', async () => {
    commands.listVms.mockResolvedValue([])
    const wrapper = mount(LibraryDebugView, {
      global: { plugins: [pinia] },
      attachTo: document.body,
    })
    await flushPromises()
    await wrapper.get('[data-test="memory"]').setValue('2048')
    commands.createVm.mockResolvedValue(vm('Linux ARM', 'aarch64', 'n1'))
    // requestSubmit() runs constraint validation, as the Create button does.
    ;(wrapper.get('[data-test="create-form"]').element as HTMLFormElement).requestSubmit()
    await flushPromises()
    expect(commands.createVm).toHaveBeenCalledTimes(1)
    expect(commands.createVm.mock.calls[0][0].system.memory_mib).toBe(2048)
    wrapper.unmount()
  })

  it('shows run state and offers the controls that fit it', async () => {
    commands.listVms.mockResolvedValue([vm('Alpine', 'aarch64', 'id-r')])
    const wrapper = mountView()
    await flushPromises()
    const runner = useVmsStore()
    const row = () => wrapper.get('[data-test="vm-Alpine"]')
    expect(wrapper.get('[data-test="state-Alpine"]').text()).toBe('Stopped')
    expect(row().find('[data-test="pause"]').exists()).toBe(false)

    await row().get('[data-test="start"]').trigger('click')
    await flushPromises()
    expect(commands.startVm).toHaveBeenCalledWith('id-r')

    const accel = { accel: 'hvf' as const, native: true, reason: 'Runs on the hypervisor.' }
    runner.applyState({ id: 'id-r', state: { state: 'running' }, accel })
    await flushPromises()
    expect(wrapper.get('[data-test="state-Alpine"]').text()).toBe('Running')
    expect(row().get('[data-test="accel"]').text()).toBe('Native · HVF')
    expect(row().find('[data-test="start"]').exists()).toBe(false)
    expect(row().get('[data-test="edit"]').attributes('disabled')).toBeDefined()
    expect(row().get('[data-test="delete"]').attributes('disabled')).toBeDefined()

    await row().get('[data-test="pause"]').trigger('click')
    expect(commands.pauseVm).toHaveBeenCalledWith('id-r')
    runner.applyState({ id: 'id-r', state: { state: 'paused' }, accel })
    await flushPromises()
    await row().get('[data-test="resume"]').trigger('click')
    expect(commands.resumeVm).toHaveBeenCalledWith('id-r')
    runner.applyState({ id: 'id-r', state: { state: 'running' }, accel })
    await flushPromises()

    // The guest ignores the power button: Force stop is offered.
    commands.shutdownVm.mockResolvedValue('timed_out')
    await row().get('[data-test="shutdown"]').trigger('click')
    await flushPromises()
    expect(commands.shutdownVm).toHaveBeenCalledWith('id-r', null)
    expect(wrapper.get('[data-test="action-error"]').text()).toContain('did not power off')
    expect(row().get('[data-test="force-stop"]').classes()).toContain('danger')
    await row().get('[data-test="force-stop"]').trigger('click')
    await flushPromises()
    expect(commands.killVm).toHaveBeenCalledWith('id-r')
    runner.applyState({ id: 'id-r', state: { state: 'stopped' }, accel })
    await flushPromises()
    expect(row().find('[data-test="start"]').exists()).toBe(true)
  })

  it('attaches an ISO to the CD drive, adding one when missing', async () => {
    const x86 = vm('Alpine x86', 'x86_64', 'id-x')
    commands.listVms.mockResolvedValue([x86])
    commands.updateVm.mockImplementation(async (config) => ({ ...x86, config }))
    const wrapper = mountView()
    await flushPromises()
    dialogOpen.mockResolvedValue('/isos/alpine.iso')
    await wrapper.get('[data-test="attach-iso"]').trigger('click')
    await flushPromises()
    expect(commands.updateVm.mock.calls[0][0].drives).toEqual([
      {
        id: 'cd0',
        kind: 'cdrom',
        interface: 'sata',
        path: '/isos/alpine.iso',
        read_only: true,
        removable: true,
      },
    ])

    // Now the drive exists: a second ISO replaces the first.
    dialogOpen.mockResolvedValue('/isos/other.iso')
    await wrapper.get('[data-test="attach-iso"]').trigger('click')
    await flushPromises()
    const drives = commands.updateVm.mock.calls[1][0].drives
    expect(drives).toHaveLength(1)
    expect(drives[0].path).toBe('/isos/other.iso')

    // Cancelled dialog: nothing changes.
    dialogOpen.mockResolvedValue(null)
    await wrapper.get('[data-test="attach-iso"]').trigger('click')
    await flushPromises()
    expect(commands.updateVm).toHaveBeenCalledTimes(2)
  })

  it('opens and closes the serial panel of a VM', async () => {
    commands.listVms.mockResolvedValue([vm('Alpine', 'aarch64', 'id-s')])
    commands.serialTail.mockResolvedValue(null)
    commands.serialUntail.mockResolvedValue(undefined)
    const wrapper = mountView()
    await flushPromises()
    expect(wrapper.find('[data-test="serial-panel"]').exists()).toBe(false)
    await wrapper.get('[data-test="serial"]').trigger('click')
    await flushPromises()
    expect(wrapper.get('[data-test="serial-panel"]').text()).toContain('Serial · Alpine')
    expect(commands.serialTail).toHaveBeenCalledWith('id-s')
    await wrapper.get('[data-test="serial-close"]').trigger('click')
    await flushPromises()
    expect(wrapper.find('[data-test="serial-panel"]').exists()).toBe(false)
    expect(commands.serialUntail).toHaveBeenCalledWith('id-s')
  })

  it('shows why a VM crashed until it starts again', async () => {
    commands.listVms.mockResolvedValue([vm('Alpine', 'aarch64', 'id-c')])
    const wrapper = mountView()
    await flushPromises()
    const runner = useVmsStore()
    expect(wrapper.find('[data-test="crash-Alpine"]').exists()).toBe(false)
    runner.applyState({
      id: 'id-c',
      state: { state: 'crashed', code: null, last_log_lines: ['qemu: terminating on signal 9'] },
      accel: null,
    })
    await flushPromises()
    const crash = wrapper.get('[data-test="crash-Alpine"]')
    expect(crash.text()).toContain('killed')
    expect(crash.text()).toContain('terminating on signal 9')
    expect(wrapper.get('[data-test="state-Alpine"]').text()).toBe('Crashed')
    expect(wrapper.find('[data-test="start"]').exists()).toBe(true)

    runner.applyState({
      id: 'id-c',
      state: { state: 'crashed', code: 1, last_log_lines: [] },
      accel: null,
    })
    await flushPromises()
    expect(wrapper.get('[data-test="crash-Alpine"]').text()).toContain('exit code 1')
    runner.applyState({ id: 'id-c', state: { state: 'starting' }, accel: null })
    await flushPromises()
    expect(wrapper.find('[data-test="crash-Alpine"]').exists()).toBe(false)
  })
})
