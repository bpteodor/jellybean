import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'

const commands = vi.hoisted(() => ({
  vmPreset: vi.fn(),
  hostInfo: vi.fn(),
  listVms: vi.fn(),
  vmDrives: vi.fn().mockResolvedValue([]),
}))
vi.mock('../bindings', () => ({ commands }))

import { DEFAULT_DISK_GIB, useWizardStore } from '../stores/wizard'
import { useVmsStore } from '../stores/vms'

function preset(arch: string, os: string) {
  return {
    config: {
      name: 'preset',
      arch,
      os,
      system: { cores: 2, memory_mib: 2048 },
      drives: [],
    },
    disk_gib: os === 'windows' ? 80 : 32,
  }
}

describe('wizard store', () => {
  beforeEach(async () => {
    setActivePinia(createPinia())
    commands.vmPreset.mockReset().mockImplementation(async (a: string, o: string) => preset(a, o))
    commands.hostInfo.mockResolvedValue({
      host_arch: 'aarch64',
      resources: { cpu_count: 8, memory_mib: 16384, disk_free_mib: 100 * 1024 },
    })
    commands.listVms.mockResolvedValue([
      { path: '/x', folder_name: 'Linux ARM', config: { id: '1', name: 'Linux ARM' } },
    ])
    const vms = useVmsStore()
    await vms.loadHost()
    await vms.load()
  })

  it('maps virtualize / emulate onto the host architecture', async () => {
    const w = useWizardStore()
    w.start()
    expect(w.open).toBe(true)
    expect(w.arch).toBeNull()
    await w.chooseMode('virtualize')
    expect(w.arch).toBe('aarch64')
    await w.chooseMode('emulate')
    expect(w.arch).toBe('x86_64')
    expect(w.dirty).toBe(true)
  })

  it('seeds the draft from the preset, with a unique suggested name and disk size', async () => {
    const w = useWizardStore()
    w.start()
    await w.chooseMode('virtualize')
    expect(w.valid.os).toBe(false)
    await w.chooseOs('linux')
    expect(commands.vmPreset).toHaveBeenLastCalledWith('aarch64', 'linux')
    expect(w.draft?.name).toBe('Linux ARM 2') // "Linux ARM" exists
    expect(w.diskGib).toBe(DEFAULT_DISK_GIB)
    expect(w.valid.os && w.valid.hardware && w.valid.summary).toBe(true)

    await w.chooseOs('windows')
    expect(w.draft?.name).toBe('Windows ARM')
    expect(w.diskGib).toBe(80) // the preset asks for more than the default
  })

  it('keeps a typed name and reseeds when the architecture changes', async () => {
    const w = useWizardStore()
    w.start()
    await w.chooseMode('virtualize')
    await w.chooseOs('linux')
    w.setName('Build box')
    await w.chooseMode('emulate')
    expect(commands.vmPreset).toHaveBeenLastCalledWith('x86_64', 'linux')
    expect(w.draft?.arch).toBe('x86_64')
    expect(w.draft?.name).toBe('Build box')
  })

  it('adds a drivers ISO as a second CD drive for Windows only', async () => {
    commands.vmPreset.mockImplementation(async (a: string, o: string) => ({
      ...preset(a, o),
      config: {
        ...preset(a, o).config,
        drives: [
          { id: 'disk0', kind: 'disk', interface: 'nvme', path: 'disks/disk0.qcow2' },
          { id: 'cd0', kind: 'cdrom', interface: 'usb', path: null },
        ],
      },
    }))
    const w = useWizardStore()
    w.start()
    await w.chooseMode('virtualize')
    await w.chooseOs('windows')
    w.isoPath = '/Win11_ARM64.iso'
    w.driversPath = '/virtio-win.iso'
    const drives = w.finalConfig!.drives
    expect(drives.map((d) => [d.id, d.interface, d.path])).toEqual([
      ['disk0', 'nvme', 'disks/disk0.qcow2'],
      ['cd0', 'usb', '/Win11_ARM64.iso'],
      ['cd1', 'usb', '/virtio-win.iso'],
    ])
    expect(drives[2]).toMatchObject({ kind: 'cdrom', read_only: true, removable: true })
    // Picking another OS keeps the file but does not attach it.
    await w.chooseOs('linux')
    expect(w.finalConfig!.drives.some((d) => d.path === '/virtio-win.iso')).toBe(false)
  })

  it('validates boot media, hardware limits, storage space and the name', async () => {
    const w = useWizardStore()
    w.start()
    await w.chooseMode('virtualize')
    await w.chooseOs('linux')
    expect(w.valid.boot).toBe(false) // ISO chosen but no file
    w.isoPath = '/a.iso'
    expect(w.valid.boot).toBe(true)
    w.bootKind = 'import'
    expect(w.valid.boot).toBe(false)
    w.importPath = '/old.qcow2'
    expect(w.valid.boot && w.valid.storage).toBe(true) // imported disk: no new disk needed

    w.bootKind = 'none'
    w.diskGib = 500 // more than the 100 GB free
    expect(w.valid.storage).toBe(false)
    w.diskGib = 64
    expect(w.valid.storage).toBe(true)

    w.draft!.system.cores = 9
    expect(w.valid.hardware).toBe(false)
    w.draft!.system.cores = 8
    w.draft!.system.memory_mib = 16384 // above 80 %
    expect(w.valid.hardware).toBe(false)

    w.setName('  ')
    expect(w.valid.summary).toBe(false)
    expect(w.valid.sharing).toBe(true)
    w.sharedDir = { path: '', readOnly: false }
    expect(w.valid.sharing).toBe(false)
  })

  it('close resets everything', async () => {
    const w = useWizardStore()
    w.start()
    await w.chooseMode('emulate')
    w.close()
    expect(w.open).toBe(false)
    expect(w.mode).toBeNull()
    expect(w.draft).toBeNull()
  })
})
