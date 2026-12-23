// Snapshots of each VM, as the detail page shows them.
import { defineStore } from 'pinia'
import { call, toApiError, type ApiError } from '../api'
import { commands, type SnapshotEligibility_Serialize, type VmSnapshot } from '../bindings'

export type SnapshotEligibility = SnapshotEligibility_Serialize
export type { VmSnapshot }

/** What a VM's snapshot list is doing. */
export type SnapshotBusy = 'loading' | 'taking' | 'restoring' | 'deleting' | null

export const useSnapshotsStore = defineStore('snapshots', {
  state: () => ({
    /** Snapshots per VM id, oldest first. */
    lists: {} as Record<string, VmSnapshot[]>,
    eligibility: {} as Record<string, SnapshotEligibility>,
    busy: {} as Record<string, SnapshotBusy>,
    /** Why the last list load failed, per VM id. */
    errors: {} as Record<string, ApiError | null>,
  }),
  getters: {
    listOf(state) {
      return (id: string): VmSnapshot[] => state.lists[id] ?? []
    },
    busyOf(state) {
      return (id: string): SnapshotBusy => state.busy[id] ?? null
    },
  },
  actions: {
    /** Loads eligibility and, when allowed, the list. Errors are kept in `errors`. */
    async load(id: string) {
      if (this.busy[id] && this.busy[id] !== 'loading') return
      this.busy[id] = 'loading'
      try {
        const e = await call(commands.snapshotEligibility, id)
        this.eligibility[id] = e
        this.lists[id] = e.allowed ? await call(commands.listSnapshots, id) : []
        this.errors[id] = null
      } catch (error) {
        this.errors[id] = toApiError(error)
      } finally {
        this.busy[id] = null
      }
    },
    /** Runs a snapshot command, then reloads the list (also when it failed). */
    async change(
      id: string,
      busy: Exclude<SnapshotBusy, 'loading' | null>,
      run: () => Promise<unknown>,
    ) {
      this.busy[id] = busy
      try {
        await run()
      } finally {
        this.busy[id] = null
        await this.load(id)
      }
    },
    async take(id: string, name: string) {
      await this.change(id, 'taking', () => call(commands.takeSnapshot, id, name))
    },
    async restore(id: string, name: string) {
      await this.change(id, 'restoring', () => call(commands.restoreSnapshot, id, name))
    },
    async remove(id: string, name: string) {
      await this.change(id, 'deleting', () => call(commands.deleteSnapshot, id, name))
    },
  },
})
