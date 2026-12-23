// Live CPU and memory use of running VMs, from `vm-stats` events (every 2 s).
import { defineStore } from 'pinia'
import { events, type VmSample } from '../bindings'

/** Samples kept per VM: two minutes at one sample every 2 s. */
export const HISTORY = 60

/** A VM's recent samples, oldest first. */
export interface StatsHistory {
  /** CPU use in percent of one host core (400 = four cores busy). */
  cpu: number[]
  /** Resident memory of QEMU, in bytes. */
  rss: number[]
}

const EMPTY: StatsHistory = { cpu: [], rss: [] }
let unlisten: (() => void) | null = null

/** CPU use as a share of the VM's own cores, 0–100. */
export function cpuShare(cpuPercent: number, cores: number): number {
  return Math.min(100, Math.max(0, cpuPercent / Math.max(1, cores)))
}

export const useStatsStore = defineStore('stats', {
  state: () => ({
    history: {} as Record<string, StatsHistory>,
  }),
  getters: {
    historyOf(state) {
      return (id: string): StatsHistory => state.history[id] ?? EMPTY
    },
    /** The latest sample, or null while none arrived (or the VM is stopped). */
    latestOf(state) {
      return (id: string): { cpu: number; rss: number } | null => {
        const h = state.history[id]
        if (!h?.cpu.length) return null
        return { cpu: h.cpu[h.cpu.length - 1], rss: h.rss[h.rss.length - 1] }
      }
    },
  },
  actions: {
    push(samples: VmSample[]) {
      for (const s of samples) {
        const h = (this.history[s.id] ??= { cpu: [], rss: [] })
        h.cpu.push(s.cpu_percent ?? 0)
        h.rss.push(s.rss_bytes ?? 0)
        if (h.cpu.length > HISTORY) h.cpu.splice(0, h.cpu.length - HISTORY)
        if (h.rss.length > HISTORY) h.rss.splice(0, h.rss.length - HISTORY)
      }
    },
    /** Forgets a VM's samples (it stopped). */
    clear(id: string) {
      delete this.history[id]
    },
    /** Listens to `vm-stats`. Idempotent; undo with `unsubscribe`. */
    async subscribe() {
      if (unlisten) return
      unlisten = () => {}
      const off = await events.vmStats.listen((e) => this.push(e.payload.stats))
      if (unlisten) unlisten = off
      else off()
    },
    unsubscribe() {
      const off = unlisten
      unlisten = null
      off?.()
    },
  },
})
