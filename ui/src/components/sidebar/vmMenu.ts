import type { MenuItem } from '../ui/MMenu.vue'
import type { DotState } from '../ui/MStatusDot.vue'

export type VmAction =
  'start' | 'stop' | 'pause' | 'resume' | 'edit' | 'clone' | 'finder' | 'delete'

/** The VM context menu for a VM in `state`. Edit and Clone wait for the settings editor (M4). */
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
    { id: 'sep1', separator: true },
    { id: 'edit', label: 'Edit Settings…', disabled: true },
    { id: 'clone', label: 'Clone…', disabled: true },
    { id: 'finder', label: 'Show in Finder' },
    { id: 'sep2', separator: true },
    { id: 'delete', label: 'Move to Trash…', danger: true, disabled: !stopped, shortcut: '⌫' },
  ]
}

/** "Could not <verb> <name>" wording for failed actions. */
export const ACTION_VERB: Record<VmAction, string> = {
  start: 'start',
  stop: 'shut down',
  pause: 'pause',
  resume: 'resume',
  edit: 'edit',
  clone: 'clone',
  finder: 'show',
  delete: 'delete',
}
