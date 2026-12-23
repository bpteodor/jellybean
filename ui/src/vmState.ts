import type { DotState } from './components/ui/MStatusDot.vue'
import { commands, type VmMenuState } from './bindings'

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

/** The VM menu items a VM in `state` allows (`null`: no VM, all off). */
export function vmMenuState(state: DotState | null): VmMenuState {
  const stopped = state !== null && isStoppedState(state)
  return {
    start: stopped,
    stop: state === 'running' || state === 'paused',
    pause: state === 'running',
    resume: state === 'paused',
    console: state !== null && !stopped,
    settings: stopped,
  }
}

/** Tells the menu bar what the focused window's VM allows; a no-op outside Tauri. */
export async function syncVmMenu(state: DotState | null): Promise<void> {
  try {
    await commands.setVmMenu(vmMenuState(state))
  } catch {
    // Not in Tauri (tests, browser preview).
  }
}
