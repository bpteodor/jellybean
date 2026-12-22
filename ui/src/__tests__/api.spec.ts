import { describe, expect, it } from 'vitest'
import { ApiError, call, isAppError, toApiError } from '../api'

describe('api', () => {
  it('recognises backend errors', () => {
    expect(isAppError({ kind: 'Busy', message: 'running' })).toBe(true)
    expect(isAppError({ kind: 'Nope', message: 'x' })).toBe(false)
    expect(isAppError('boom')).toBe(false)
  })

  it('normalises errors to ApiError', () => {
    const fromBackend = toApiError({ kind: 'NotFound', message: 'no VM' })
    expect(fromBackend).toBeInstanceOf(ApiError)
    expect(fromBackend.kind).toBe('NotFound')
    expect(fromBackend.message).toBe('no VM')
    expect(toApiError('ipc down').kind).toBe('Unknown')
    expect(toApiError(new Error('x')).message).toBe('x')
  })

  it('passes arguments and results through call()', async () => {
    const add = async (a: number, b: number) => a + b
    await expect(call(add, 2, 3)).resolves.toBe(5)
  })

  it('rejects with ApiError when the command fails', async () => {
    const failing = async () => {
      throw { kind: 'Qemu', message: 'qemu exited' }
    }
    await expect(call(failing)).rejects.toMatchObject({ kind: 'Qemu', message: 'qemu exited' })
  })
})
