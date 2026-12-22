import { defineStore } from 'pinia'
import { call } from '../api'
import { useLibraryStore } from './library'
import {
  commands,
  events,
  type AccelChoice,
  type ShutdownOutcome,
  type VmState_Serialize,
  type VmStateChanged_Serialize,
} from '../bindings'

export type VmState = VmState_Serialize
export type RunState = VmState['state']

/** What the UI knows about one VM's run state. */
export interface VmRun {
  state: VmState
  accel: AccelChoice | null
}

const STOPPED: VmRun = { state: { state: 'stopped' }, accel: null }

/** True while a QEMU process exists for the VM. */
export function isActive(state: RunState): boolean {
  return state !== 'stopped' && state !== 'crashed'
}

/** Run states of all VMs, kept current from the backend's `vm-state` events. */
export const useRunnerStore = defineStore('runner', {
  state: () => ({
    runs: {} as Record<string, VmRun>,
    listening: false,
  }),
  getters: {
    /** The VM's run state (Stopped when the backend never reported one). */
    runOf(state) {
      return (id: string): VmRun => state.runs[id] ?? STOPPED
    },
  },
  actions: {
    /** Subscribes to `vm-state` events, then loads the current states. Idempotent. */
    async listen() {
      if (this.listening) return
      this.listening = true
      await events.vmState.listen((event) => this.apply(event.payload))
      for (const s of await call(commands.getVmStates)) this.apply(s)
    },
    apply(event: VmStateChanged_Serialize) {
      const before = this.runs[event.id]?.state.state
      this.runs[event.id] = { state: event.state, accel: event.accel ?? null }
      if (event.state.state === 'starting' && before !== 'starting') {
        useLibraryStore().touch(event.id)
      }
    },
    async start(id: string) {
      await call(commands.startVm, id)
    },
    async pause(id: string) {
      await call(commands.pauseVm, id)
    },
    async resume(id: string) {
      await call(commands.resumeVm, id)
    },
    /** Asks the guest to power off; `timed_out` means it is still running. */
    async shutDown(id: string): Promise<ShutdownOutcome> {
      return await call(commands.shutdownVm, id, null)
    },
    async reset(id: string) {
      await call(commands.resetVm, id)
    },
    async forceStop(id: string) {
      await call(commands.killVm, id)
    },
  },
})
