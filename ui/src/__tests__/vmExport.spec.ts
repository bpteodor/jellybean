import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'

const m = vi.hoisted(() => ({
  exportName: vi.fn(),
  exportVm: vi.fn(),
  save: vi.fn(),
}))
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn(), save: m.save }))
vi.mock('../bindings', () => ({
  commands: { exportName: m.exportName, exportVm: m.exportVm },
  events: {},
}))

import { chooseAndExport } from '../vmActions'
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
