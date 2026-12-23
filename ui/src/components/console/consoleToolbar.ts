import type { MenuItem } from '../ui/MMenu.vue'
import type { RunState } from '../../stores/vms'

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
