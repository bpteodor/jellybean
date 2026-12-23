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
