import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'

const m = vi.hoisted(() => ({
  exportName: vi.fn(),
  exportVm: vi.fn(),
  importVm: vi.fn(),
  addExistingVm: vi.fn(),
  vmDrives: vi.fn().mockResolvedValue([]),
  save: vi.fn(),
  open: vi.fn(),
}))
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: m.open, save: m.save }))
vi.mock('../bindings', () => ({
  commands: {
    exportName: m.exportName,
    exportVm: m.exportVm,
    importVm: m.importVm,
    addExistingVm: m.addExistingVm,
    vmDrives: m.vmDrives,
  },
  events: { libraryChanged: { emit: vi.fn().mockResolvedValue(undefined) } },
}))

import { chooseAndAddExisting, chooseAndExport, chooseAndImportVm } from '../vmActions'
import { useVmsStore } from '../stores/vms'
import { useOpsStore } from '../stores/ops'
import { useToastsStore } from '../stores/toasts'

beforeEach(() => {
  setActivePinia(createPinia())
  vi.clearAllMocks()
  m.exportName.mockResolvedValue('Debian.jellybean.tar.zst')
  m.exportVm.mockResolvedValue(null)
})

describe('chooseAndExport', () => {
  it('suggests the archive name and exports where the user saves', async () => {
    m.save.mockResolvedValue('/Users/me/Desktop/Debian.jellybean.tar.zst')
    expect(await chooseAndExport('id1', 'Debian')).toBe(true)
    expect(m.save).toHaveBeenCalledWith(
      expect.objectContaining({ defaultPath: 'Debian.jellybean.tar.zst' }),
    )
    expect(m.exportVm).toHaveBeenCalledWith(
      expect.any(String),
      'id1',
      '/Users/me/Desktop/Debian.jellybean.tar.zst',
    )
    expect(useToastsStore().items.at(-1)?.title).toBe('Exported Debian')
    expect(useOpsStore().running).toEqual([])
  })

  it('restores the full ending when the save panel kept only part of it', async () => {
    for (const picked of ['/d/Debian.zst', '/d/Debian', '/d/Debian.tar.zst']) {
      m.save.mockResolvedValue(picked)
      await chooseAndExport('id1', 'Debian')
      expect(m.exportVm).toHaveBeenLastCalledWith(
        expect.any(String),
        'id1',
        '/d/Debian.jellybean.tar.zst',
      )
    }
  })

  it('does nothing when cancelled and shows a failure', async () => {
    m.save.mockResolvedValue(null)
    expect(await chooseAndExport('id1', 'Debian')).toBe(false)
    expect(m.exportVm).not.toHaveBeenCalled()

    m.save.mockResolvedValue('/d/Debian.jellybean.tar.zst')
    m.exportVm.mockRejectedValue({ kind: 'Busy', message: '"Debian" is running.' })
    expect(await chooseAndExport('id1', 'Debian')).toBe(false)
    const toast = useToastsStore().items.at(-1)
    expect(toast?.title).toBe('Could not export Debian')
    expect(toast?.message).toContain('is running')
  })
})

describe('chooseAndImportVm', () => {
  const entry = (renewed: boolean) => ({
    renewed,
    entry: {
      path: '/lib/Debian.jellybean',
      folder_name: 'Debian',
      config: { id: 'new-id', name: 'Debian' },
      error: null,
      last_used: null,
    },
  })

  it('imports the chosen archive and adds it to the list', async () => {
    m.open.mockResolvedValue('/d/Debian.jellybean.tar.zst')
    m.importVm.mockResolvedValue(entry(false))
    expect(await chooseAndImportVm()).toBe('new-id')
    expect(m.importVm).toHaveBeenCalledWith(expect.any(String), '/d/Debian.jellybean.tar.zst')
    expect(useVmsStore().vms.map((v) => v.config?.id)).toEqual(['new-id'])
    expect(useToastsStore().items.at(-1)?.title).toBe('Imported Debian')
    expect(useOpsStore().running).toEqual([])
  })

  it('says when the copy got a new identity, and reports failures', async () => {
    m.open.mockResolvedValue('/d/Debian.jellybean.tar.zst')
    m.importVm.mockResolvedValue(entry(true))
    await chooseAndImportVm()
    expect(useToastsStore().items.at(-1)?.message).toContain('its own identity')

    m.importVm.mockRejectedValue({
      kind: 'InvalidConfig',
      message: 'x.tar.zst is not a VM exported by Jellybean.',
    })
    expect(await chooseAndImportVm()).toBeNull()
    expect(useToastsStore().items.at(-1)?.title).toBe('Could not import Debian.jellybean.tar.zst')

    m.open.mockResolvedValue(null)
    m.importVm.mockClear()
    expect(await chooseAndImportVm()).toBeNull()
    expect(m.importVm).not.toHaveBeenCalled()
  })
})

describe('chooseAndAddExisting', () => {
  it('adds the chosen folder and reports refusals', async () => {
    m.open.mockResolvedValue('/Volumes/Big/Old.jellybean')
    m.addExistingVm.mockResolvedValue({
      path: '/Volumes/Big/Old.jellybean',
      folder_name: 'Old',
      config: { id: 'old', name: 'Old' },
      error: null,
      last_used: null,
      external: true,
    })
    expect(await chooseAndAddExisting()).toBe('old')
    expect(m.open).toHaveBeenCalledWith(expect.objectContaining({ directory: true }))
    expect(m.addExistingVm).toHaveBeenCalledWith('/Volumes/Big/Old.jellybean')
    expect(useVmsStore().vms[0]?.external).toBe(true)
    expect(useToastsStore().items.at(-1)?.title).toBe('Added Old')

    m.addExistingVm.mockRejectedValue({
      kind: 'InvalidConfig',
      message: 'Old.jellybean is already in the library.',
    })
    expect(await chooseAndAddExisting()).toBeNull()
    expect(useToastsStore().items.at(-1)?.message).toContain('already in the library')
  })
})
