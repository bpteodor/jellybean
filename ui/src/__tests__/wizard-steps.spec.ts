import { beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'

const commands = vi.hoisted(() => ({
  vmPreset: vi.fn(),
  hostInfo: vi.fn(),
  listVms: vi.fn().mockResolvedValue([]),
  vmDrives: vi.fn().mockResolvedValue([]),
}))
vi.mock('../bindings', () => ({ commands }))
const dialogOpen = vi.hoisted(() => vi.fn())
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: dialogOpen }))

import ModeStep from '../components/wizard/steps/ModeStep.vue'
import OsStep from '../components/wizard/steps/OsStep.vue'
import BootStep from '../components/wizard/steps/BootStep.vue'
import StorageStep from '../components/wizard/steps/StorageStep.vue'
import SharingStep from '../components/wizard/steps/SharingStep.vue'
import SummaryStep from '../components/wizard/steps/SummaryStep.vue'
import HardwareStep, { memoryText } from '../components/wizard/steps/HardwareStep.vue'
import { useVmsStore } from '../stores/vms'
import { useWizardStore } from '../stores/wizard'

export function presetFor(arch: string, os: string) {
  return {
    config: {
      name: 'p',
      arch,
      os,
      system: { cores: 2, memory_mib: 2048, firmware: 'uefi', machine: 'virt', cpu_model: 'host' },
      drives: [],
    },
    disk_gib: 32,
  }
}

beforeEach(async () => {
  setActivePinia(createPinia())
  commands.vmPreset.mockReset().mockImplementation(async (a: string, o: string) => presetFor(a, o))
  commands.hostInfo.mockResolvedValue({
    host_arch: 'aarch64',
    guests: [
      { arch: 'aarch64', native: true, accelerators: ['hvf', 'tcg'] },
      { arch: 'x86_64', native: false, accelerators: ['tcg'] },
    ],
    resources: { cpu_count: 8, memory_mib: 16384, disk_free_mib: 200 * 1024 },
  })
  await useVmsStore().loadHost()
  useWizardStore().start()
})

describe('ModeStep', () => {
  it('offers virtualize (host arch, fast) and emulate (other arch, slower)', async () => {
    const w = mount(ModeStep)
    const virt = w.get('[data-test="mode-virtualize"]')
    expect(virt.text()).toContain('Virtualize ARM (AArch64)')
    expect(virt.text()).toContain('fast')
    expect(w.get('[data-test="mode-emulate"]').text()).toContain('Emulate x86_64')
    await w.get('[data-test="mode-emulate"]').trigger('click')
    await flushPromises()
    expect(useWizardStore().arch).toBe('x86_64')
    expect(w.get('[data-test="mode-emulate"]').attributes('aria-checked')).toBe('true')
  })
})

describe('OsStep', () => {
  it('applies the preset for the picked OS and notes drivers for Windows', async () => {
    const wizard = useWizardStore()
    await wizard.chooseMode('virtualize')
    const w = mount(OsStep)
    expect(w.find('[data-test="windows-note"]').exists()).toBe(false)
    await w.get('[data-test="os-linux"]').trigger('click')
    await flushPromises()
    expect(commands.vmPreset).toHaveBeenLastCalledWith('aarch64', 'linux')
    expect(wizard.draft?.os).toBe('linux')
    await w.get('[data-test="os-windows"]').trigger('click')
    await flushPromises()
    expect(wizard.draft?.os).toBe('windows')
    expect(w.get('[data-test="windows-note"]').text()).toContain('virtio-win')
    expect(w.get('[data-test="os-windows"]').attributes('aria-checked')).toBe('true')
  })
})

describe('BootStep', () => {
  it('picks an ISO or a disk image with the file dialog and offers BIOS only on x86', async () => {
    const wizard = useWizardStore()
    await wizard.chooseMode('virtualize')
    await wizard.chooseOs('linux')
    const w = mount(BootStep)
    expect(w.find('[data-test="boot-firmware"]').exists()).toBe(false) // ARM: UEFI only
    dialogOpen.mockResolvedValueOnce('/Users/me/alpine.iso')
    await w.get('[data-test="choose-iso"]').trigger('click')
    await flushPromises()
    expect(wizard.isoPath).toBe('/Users/me/alpine.iso')
    expect(w.get('[data-test="iso-path"]').text()).toBe('alpine.iso')
    expect(wizard.valid.boot).toBe(true)

    await w.get('[data-test="boot-import"]').trigger('click')
    expect(wizard.valid.boot).toBe(false)
    dialogOpen.mockResolvedValueOnce(null) // cancelled
    await w.get('[data-test="choose-disk"]').trigger('click')
    await flushPromises()
    expect(wizard.importPath).toBeNull()
    dialogOpen.mockResolvedValueOnce('/vms/old.vmdk')
    await w.get('[data-test="choose-disk"]').trigger('click')
    await flushPromises()
    expect(wizard.importPath).toBe('/vms/old.vmdk')

    await wizard.chooseMode('emulate')
    await flushPromises()
    const select = w.get('[data-test="boot-firmware"] select')
    ;(select.element as HTMLSelectElement).value = '1'
    await select.trigger('change')
    expect(wizard.draft?.system.firmware).toBe('bios')
  })
})

describe('BootStep drivers ISO', () => {
  it('offers the virtio-win ISO for Windows only', async () => {
    const wizard = useWizardStore()
    await wizard.chooseMode('virtualize')
    await wizard.chooseOs('linux')
    const w = mount(BootStep)
    expect(w.find('[data-test="drivers"]').exists()).toBe(false)
    await wizard.chooseOs('windows')
    await flushPromises()
    expect(w.get('[data-test="drivers"]').text()).toContain('virtio-win')
    dialogOpen.mockResolvedValueOnce('/Users/me/virtio-win-0.1.285.iso')
    await w.get('[data-test="choose-drivers"]').trigger('click')
    await flushPromises()
    expect(wizard.driversPath).toBe('/Users/me/virtio-win-0.1.285.iso')
    expect(w.get('[data-test="drivers-path"]').text()).toBe('virtio-win-0.1.285.iso')
    await w.get('[data-test="clear-drivers"]').trigger('click')
    expect(wizard.driversPath).toBeNull()
  })
})

describe('HardwareStep', () => {
  it('limits the sliders to the host and marks the recommended values', async () => {
    const wizard = useWizardStore()
    await wizard.chooseMode('virtualize')
    await wizard.chooseOs('linux')
    const w = mount(HardwareStep)
    const cores = w.get('[data-test="hw-cores"] input')
    expect(cores.attributes('max')).toBe('8')
    expect(w.get('[data-test="hw-cores"]').text()).toContain('2 cores')
    expect(w.get('[data-test="hw-cores"] .m-slider__mark').text()).toBe('recommended')
    const memory = w.get('[data-test="hw-memory"] input')
    expect(memory.attributes('min')).toBe('512')
    expect(memory.attributes('max')).toBe('13056') // 80 % of 16 GB, in 256 MiB steps
    expect(w.get('[data-test="hw-memory"]').text()).toContain('2 GB')

    ;(cores.element as HTMLInputElement).value = '4'
    await cores.trigger('input')
    ;(memory.element as HTMLInputElement).value = '1536'
    await memory.trigger('input')
    expect(wizard.draft?.system.cores).toBe(4)
    expect(wizard.draft?.system.memory_mib).toBe(1536)
    expect(w.get('[data-test="hw-memory"]').text()).toContain('1.5 GB')
    expect(wizard.valid.hardware).toBe(true)
  })

  it('formats memory sizes', () => {
    expect(memoryText(512)).toBe('512 MB')
    expect(memoryText(1280)).toBe('1.25 GB')
    expect(memoryText(8192)).toBe('8 GB')
    expect(memoryText(13056)).toBe('12.8 GB')
  })
})

describe('StorageStep', () => {
  it('sizes the new disk against the free space, or skips it for an imported disk', async () => {
    const wizard = useWizardStore()
    await wizard.chooseMode('virtualize')
    await wizard.chooseOs('linux')
    const w = mount(StorageStep)
    expect(w.get('[data-test="storage-size"] input').element).toHaveProperty('value', '64')
    expect(w.get('[data-test="storage-free"]').text()).toContain('200 GB free')
    await w.get('[data-test="storage-preset-128"]').trigger('click')
    expect(wizard.diskGib).toBe(128)
    wizard.diskGib = 300
    await flushPromises()
    expect(w.text()).toContain('Only 200 GB are free.')
    expect(wizard.valid.storage).toBe(false)
    expect(w.get('[data-test="storage-preset-256"]').attributes('disabled')).toBeDefined()

    wizard.bootKind = 'import'
    wizard.importPath = '/vms/old.qcow2'
    await flushPromises()
    expect(w.get('[data-test="storage-imported"]').text()).toContain('old.qcow2')
    expect(w.find('[data-test="storage-size"]').exists()).toBe(false)
    expect(wizard.valid.storage).toBe(true)
  })
})

describe('SharingStep', () => {
  it('shares a chosen folder, read-only on request, and can be skipped', async () => {
    const wizard = useWizardStore()
    const w = mount(SharingStep)
    expect(wizard.valid.sharing).toBe(true) // skipping is fine
    dialogOpen.mockResolvedValueOnce('/Users/me/Projects')
    await w.get('[data-test="share-choose"]').trigger('click')
    await flushPromises()
    expect(dialogOpen).toHaveBeenLastCalledWith(expect.objectContaining({ directory: true }))
    expect(w.get('[data-test="share-path"]').text()).toBe('/Users/me/Projects')
    await w.get('[data-test="share-read-only"] [role="switch"]').trigger('click')
    expect(wizard.sharedDir).toEqual({ path: '/Users/me/Projects', readOnly: true })
    await w.get('[data-test="share-remove"]').trigger('click')
    expect(wizard.sharedDir).toBeNull()
  })
})

describe('SummaryStep', () => {
  it('edits the name and icon and summarises every answer with a way back', async () => {
    const wizard = useWizardStore()
    await wizard.chooseMode('emulate')
    await wizard.chooseOs('linux')
    wizard.isoPath = '/isos/debian-13.iso'
    wizard.diskGib = 32
    wizard.sharedDir = { path: '/Users/me/src', readOnly: true }
    const w = mount(SummaryStep)
    const list = w.get('[data-test="summary-list"]').text()
    expect(list).toContain('x86_64 · emulated')
    expect(list).toContain('ISO · debian-13.iso')
    expect(list).toContain('UEFI') // x86 shows the firmware
    expect(list).toContain('2 cores · 2 GB')
    expect(list).toContain('New · 32 GB')
    expect(list).toContain('/Users/me/src · read-only')

    await w.get('[data-test="summary-name"] input').setValue('Debian box')
    expect(wizard.draft?.name).toBe('Debian box')
    expect(wizard.nameEdited).toBe(true)

    await w.get('[data-test="icon-bsd"]').trigger('click')
    expect(wizard.draft?.icon).toBe('bsd')
    await w.get('[data-test="icon-linux"]').trigger('click')
    expect(wizard.draft?.icon).toBeNull() // the OS default follows the OS

    await w.get('[data-test="summary-change-hardware"]').trigger('click')
    expect(wizard.step).toBe('hardware')
  })
})
