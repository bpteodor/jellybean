import type { MenuItem } from '../ui/MMenu.vue'
import type { RunState } from '../../stores/vms'
import { discLabel, discName, type CdDrive } from '../../media'

export type PowerAction = 'stop' | 'forceStop' | 'reset'

/** The power menu for a VM in `state`. */
export function powerMenuItems(state: RunState): MenuItem[] {
  const up = state === 'running' || state === 'paused'
  return [
    { id: 'stop', label: 'Shut Down', disabled: !up },
    { id: 'reset', label: 'Reset', disabled: !up },
    { id: 'sep', separator: true },
    {
      id: 'forceStop',
      label: 'Force Stop…',
      danger: true,
      disabled: !(up || state === 'stopping'),
    },
  ]
}

const pad = (n: number) => String(n).padStart(2, '0')

/** Default screenshot file name: `<name> 2026-12-23 at 10.31.05.png`. */
export function screenshotName(vmName: string, at = new Date()): string {
  const date = `${at.getFullYear()}-${pad(at.getMonth() + 1)}-${pad(at.getDate())}`
  const time = `${pad(at.getHours())}.${pad(at.getMinutes())}.${pad(at.getSeconds())}`
  const safe = vmName.replace(/[/\\:]/g, '-')
  return `${safe} ${date} at ${time}.png`
}

/** A CD drive's menu action: `insert:<drive id>` or `eject:<drive id>`. */
export type MediaAction = { action: 'insert' | 'eject'; driveId: string }

/**
 * The disc menu: for each CD drive "Choose disc image…" and, when it holds one, "Eject <file>".
 * Drives are named when there are several. Empty when the VM has no CD drive.
 */
export function mediaMenuItems(cds: CdDrive[]): MenuItem[] {
  const items: MenuItem[] = []
  cds.forEach((d, i) => {
    if (i > 0) items.push({ id: `sep-${d.id}`, separator: true })
    const where = cds.length > 1 ? ` (${d.id})` : ''
    items.push({ id: `insert:${d.id}`, label: `Choose Disc Image${where}…` })
    items.push({
      id: `eject:${d.id}`,
      label: d.path ? `Eject ${discName(d.path)}` : `Eject${where}`,
      disabled: !d.path,
    })
  })
  return items
}

/** Parses a {@link mediaMenuItems} id. */
export function parseMediaAction(id: string): MediaAction | null {
  const m = /^(insert|eject):(.+)$/.exec(id)
  return m ? { action: m[1] as MediaAction['action'], driveId: m[2] } : null
}

/** What the toolbar shows next to the disc button: the first drive's disc, "+n" for more. */
export function mediaSummary(cds: CdDrive[]): string {
  if (!cds.length) return ''
  const first = discLabel(cds[0])
  return cds.length > 1 ? `${first} +${cds.length - 1}` : first
}
