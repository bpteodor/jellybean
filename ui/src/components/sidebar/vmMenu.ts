import type { MenuItem } from '../ui/MMenu.vue'
import type { DotState } from '../ui/MStatusDot.vue'

export type VmAction =
  | 'start'
  | 'stop'
  | 'pause'
  | 'resume'
  | 'console'
  | 'edit'
  | 'clone'
  | 'attachIso'
  | 'importDisk'
  | 'export'
  | 'finder'
  | 'delete'

/** The VM context menu for a VM in `state`. Changing a VM's files needs it stopped. */
export function vmMenuItems(state: DotState): MenuItem[] {
  const stopped = state === 'stopped' || state === 'crashed'
  const running = state === 'running'
  const paused = state === 'paused'
  return [
    { id: 'start', label: 'Start', disabled: !stopped, shortcut: '↩' },
    { id: 'stop', label: 'Shut Down', disabled: !(running || paused) },
    paused
      ? { id: 'resume', label: 'Resume' }
      : { id: 'pause', label: 'Pause', disabled: !running },
    { id: 'console', label: 'Open Console', disabled: stopped },
    { id: 'sep1', separator: true },
    { id: 'edit', label: 'Edit Settings…', disabled: !stopped },
    { id: 'clone', label: 'Clone…', disabled: !stopped },
    { id: 'attachIso', label: 'Attach ISO…', disabled: !stopped },
    { id: 'importDisk', label: 'Import Disk…', disabled: !stopped },
    { id: 'export', label: 'Export…', disabled: !stopped },
    { id: 'finder', label: 'Show in Finder' },
    { id: 'sep2', separator: true },
    { id: 'delete', label: 'Move to Trash…', danger: true, disabled: !stopped, shortcut: '⌫' },
  ]
}
