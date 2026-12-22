import { beforeEach, describe, expect, it } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'

import { newOpId, useOpsStore } from '../stores/ops'

describe('useOpsStore', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
  })

  it('tracks progress of a running operation', () => {
    const ops = useOpsStore()
    const id = ops.start('Importing disk.vmdk', 'op1')
    expect(id).toBe('op1')
    expect(ops.running.map((o) => o.id)).toEqual(['op1'])
    ops.progress({ op_id: 'op1', percent: 42.5 })
    expect(ops.ops.op1.percent).toBe(42.5)
    // Progress never goes backwards and unknown ids are ignored.
    ops.progress({ op_id: 'op1', percent: 10 })
    ops.progress({ op_id: 'other', percent: 50 })
    expect(ops.ops.op1.percent).toBe(42.5)
    ops.finish('op1')
    expect(ops.ops.op1).toMatchObject({ state: 'done', percent: 100 })
    expect(ops.running).toEqual([])
  })

  it('records failures and can remove operations', () => {
    const ops = useOpsStore()
    ops.start('x', 'op2')
    ops.fail('op2', 'qemu-img failed')
    expect(ops.ops.op2).toMatchObject({ state: 'failed', error: 'qemu-img failed' })
    ops.progress({ op_id: 'op2', percent: 90 })
    expect(ops.ops.op2.percent).toBe(0)
    ops.remove('op2')
    expect(ops.ops.op2).toBeUndefined()
  })

  it('makes unique ids', () => {
    expect(newOpId()).not.toBe(newOpId())
  })
})
