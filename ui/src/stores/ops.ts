import { defineStore } from 'pinia'
import { events, type OpProgress } from '../bindings'

/** A long-running backend operation (e.g. a disk import) the UI is waiting for. */
export interface Op {
  id: string
  /** What is happening, e.g. "Importing ubuntu.vmdk". */
  label: string
  /** 0–100. */
  percent: number
  state: 'running' | 'done' | 'failed'
  error: string | null
}

let nextLocalId = 0

/** A fresh operation id (sent to the backend, which echoes it in `op-progress`). */
export function newOpId(): string {
  const c = globalThis.crypto as Crypto | undefined
  return c?.randomUUID ? c.randomUUID() : `op-${Date.now()}-${++nextLocalId}`
}

export const useOpsStore = defineStore('ops', {
  state: () => ({
    ops: {} as Record<string, Op>,
    listening: false,
  }),
  getters: {
    running(state): Op[] {
      return Object.values(state.ops).filter((op) => op.state === 'running')
    },
  },
  actions: {
    /** Registers a new running operation and returns its id. */
    start(label: string, id: string = newOpId()): string {
      this.ops[id] = { id, label, percent: 0, state: 'running', error: null }
      return id
    },
    /** Applies an `op-progress` event. Unknown ids are ignored. */
    progress(event: OpProgress) {
      const op = this.ops[event.op_id]
      // `percent` is null only if the backend sent NaN.
      if (op && op.state === 'running' && event.percent !== null)
        op.percent = Math.min(100, Math.max(op.percent, event.percent))
    },
    finish(id: string) {
      const op = this.ops[id]
      if (op) {
        op.state = 'done'
        op.percent = 100
      }
    },
    fail(id: string, message: string) {
      const op = this.ops[id]
      if (op) {
        op.state = 'failed'
        op.error = message
      }
    },
    remove(id: string) {
      delete this.ops[id]
    },
    /** Subscribes to `op-progress` events once for the app's lifetime. */
    async listen() {
      if (this.listening) return
      this.listening = true
      await events.opProgress.listen((event) => this.progress(event.payload))
    },
  },
})
