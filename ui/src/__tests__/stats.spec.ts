import { beforeEach, describe, expect, it, vi } from 'vitest'
import { mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'

const listeners = vi.hoisted(() => [] as ((e: { payload: unknown }) => void)[])
vi.mock('../bindings', () => ({
  commands: {},
  events: {
    vmStats: {
      listen: vi.fn(async (fn: (e: { payload: unknown }) => void) => {
        listeners.push(fn)
        return () => listeners.splice(listeners.indexOf(fn), 1)
      }),
    },
  },
}))

import MSparkline from '../components/ui/MSparkline.vue'
import VmLiveStats from '../components/detail/VmLiveStats.vue'
import { HISTORY, cpuShare, useStatsStore } from '../stores/stats'
import { useVmsStore } from '../stores/vms'

const sample = (id: string, cpu: number, rss: number) => ({ id, cpu_percent: cpu, rss_bytes: rss })

describe('stats store', () => {
  beforeEach(() => setActivePinia(createPinia()))

  it('keeps the last samples per VM from vm-stats events', async () => {
    const store = useStatsStore()
    await store.subscribe()
    await store.subscribe()
    expect(listeners).toHaveLength(1)
    for (let i = 0; i < HISTORY + 5; i++) {
      listeners[0]({ payload: { stats: [sample('a', i, i * 10), sample('b', 1, 2)] } })
    }
    expect(store.historyOf('a').cpu).toHaveLength(HISTORY)
    expect(store.historyOf('a').cpu[0]).toBe(5)
    expect(store.latestOf('a')).toEqual({ cpu: HISTORY + 4, rss: (HISTORY + 4) * 10 })
    expect(store.latestOf('nope')).toBeNull()
    store.unsubscribe()
    expect(listeners).toHaveLength(0)
  })

  it('forgets a VM once it stops', () => {
    useStatsStore().push([sample('a', 50, 1)])
    useVmsStore().applyState({ id: 'a', state: { state: 'running' }, accel: null })
    expect(useStatsStore().latestOf('a')).not.toBeNull()
    useVmsStore().applyState({ id: 'a', state: { state: 'stopped' }, accel: null })
    expect(useStatsStore().latestOf('a')).toBeNull()
  })

  it('scales CPU to the VM cores', () => {
    expect(cpuShare(200, 4)).toBe(50)
    expect(cpuShare(900, 4)).toBe(100)
    expect(cpuShare(30, 0)).toBe(30)
  })
})

describe('MSparkline', () => {
  it('draws newest on the right, scaled to max', () => {
    const w = mount(MSparkline, {
      props: { values: [0, 50, 100], max: 100, capacity: 5, width: 40, height: 20, label: 'CPU' },
    })
    // 5 slots over 40 px: the 3 values sit in the last 3 (x = 20, 30, 40).
    expect(w.get('polyline').attributes('points')).toBe('20,18 30,10 40,2')
    expect(w.get('[data-test="sparkline-dot"]').attributes('cx')).toBe('40')
    expect(w.attributes('aria-label')).toBe('CPU')
  })

  it('handles empty and single values', () => {
    const empty = mount(MSparkline, { props: { values: [], label: 'x' } })
    expect(empty.find('polyline').exists()).toBe(false)
    expect(empty.find('circle').exists()).toBe(false)
    const one = mount(MSparkline, { props: { values: [3], label: 'x' } })
    expect(one.find('polyline').exists()).toBe(false)
    expect(one.find('circle').exists()).toBe(true)
  })
})

describe('VmLiveStats', () => {
  beforeEach(() => setActivePinia(createPinia()))

  it('shows the latest CPU share and memory', async () => {
    const w = mount(VmLiveStats, { props: { vmId: 'a', cores: 4, memoryMib: 2048 } })
    expect(w.get('[data-test="live-cpu"]').text()).toContain('—')
    useStatsStore().push([sample('a', 100, 300 * 1024 * 1024)])
    useStatsStore().push([sample('a', 200, 512 * 1024 * 1024)])
    await w.vm.$nextTick()
    expect(w.get('[data-test="live-cpu"]').text()).toContain('50 %')
    expect(w.get('[data-test="live-cpu"]').text()).toContain('of 4 cores')
    expect(w.get('[data-test="live-ram"]').text()).toContain('512 MB')
    expect(w.get('[data-test="live-ram"]').text()).toContain('of 2 GB given to the VM')
  })
})
