// VM actions as the UI triggers them: the vms store call plus the user feedback (toasts).
import type { ShutdownOutcome } from './bindings'
import { attempt } from './notify'
import { useToastsStore } from './stores/toasts'
import { useVmsStore } from './stores/vms'

export type RunAction = 'start' | 'stop' | 'pause' | 'resume' | 'reset' | 'forceStop'

const VERB: Record<RunAction, string> = {
  start: 'start',
  stop: 'shut down',
  pause: 'pause',
  resume: 'resume',
  reset: 'reset',
  forceStop: 'force stop',
}

/**
 * Runs `action` on the VM; a failure shows a toast. A shutdown the guest ignores shows a warning
 * and resolves to `'timed_out'`; other actions resolve to `undefined`.
 */
export async function runVmAction(
  action: RunAction,
  id: string,
  name: string,
): Promise<ShutdownOutcome | undefined> {
  const store = useVmsStore()
  const outcome = await attempt(`Could not ${VERB[action]} ${name}`, async () => {
    if (action === 'stop') return await store.stop(id)
    await store[action](id)
    return undefined
  })
  if (outcome === 'timed_out') {
    useToastsStore().push({
      kind: 'warning',
      title: `${name} did not shut down`,
      message: 'The guest ignored the request. Force stop ends it at once.',
    })
  }
  return outcome
}
