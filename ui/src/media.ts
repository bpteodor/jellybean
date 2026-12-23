// What is in a VM's CD drives: the settings, overlaid with what QEMU reports while it runs.
import type { MediaState_Serialize, VmConfig_Serialize } from './bindings'

export type MediaState = MediaState_Serialize

/** One CD drive as the UI shows it. */
export interface CdDrive {
  id: string
  /** The disc image (absolute path), or null when the drive is empty. */
  path: string | null
  /** The guest (or an eject) opened the tray. Only known while the VM runs. */
  trayOpen: boolean
}

/** The file name of a path. */
export const discName = (path: string) => path.split(/[\\/]/).pop() ?? path

/**
 * The CD drives of `config` in config order. `live` (from `vm_media`, while the VM runs) wins for
 * each drive it reports: the guest may have ejected the disc since the VM started.
 */
export function cdDrives(config: VmConfig_Serialize, live?: MediaState[] | null): CdDrive[] {
  return config.drives
    .filter((d) => d.kind === 'cdrom')
    .map((d) => {
      const now = live?.find((m) => m.drive_id === d.id)
      return now
        ? { id: d.id, path: now.path, trayOpen: now.tray_open }
        : { id: d.id, path: d.path, trayOpen: false }
    })
}

/** A short description of what is in the drive: the disc name, "Tray open" or "No disc". */
export function discLabel(cd: CdDrive): string {
  if (cd.path) return discName(cd.path)
  return cd.trayOpen ? 'Tray open' : 'No disc'
}
