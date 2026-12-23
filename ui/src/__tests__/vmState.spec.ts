import { describe, expect, it } from 'vitest'
import { vmMenuState } from '../vmState'

describe('vmMenuState', () => {
  it('enables what the VM state allows', () => {
    expect(vmMenuState(null)).toEqual({
      start: false,
      stop: false,
      pause: false,
      resume: false,
      console: false,
      settings: false,
    })
    expect(vmMenuState('stopped')).toMatchObject({ start: true, settings: true, console: false })
    expect(vmMenuState('crashed')).toMatchObject({ start: true })
    expect(vmMenuState('running')).toMatchObject({
      start: false,
      stop: true,
      pause: true,
      resume: false,
      console: true,
      settings: false,
    })
    expect(vmMenuState('paused')).toMatchObject({ stop: true, pause: false, resume: true })
    expect(vmMenuState('starting')).toMatchObject({ start: false, stop: false, console: true })
  })
})
