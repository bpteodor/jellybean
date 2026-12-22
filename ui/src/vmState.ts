import type { DotState } from './components/ui/MStatusDot.vue'

/** User-facing names of the VM run states. */
export const STATE_LABEL: Record<DotState, string> = {
  stopped: 'Stopped',
  starting: 'Starting…',
  running: 'Running',
  paused: 'Paused',
  stopping: 'Shutting down…',
  crashed: 'Crashed',
}

/** No QEMU process: the VM can be started, edited or deleted. */
export function isStoppedState(state: DotState): boolean {
  return state === 'stopped' || state === 'crashed'
}
