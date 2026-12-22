import { describe, expect, it } from 'vitest'
import { vmSpeed } from '../components/detail/speed'
import type { HostInfo_Serialize } from '../bindings'

const host = {
  host_arch: 'aarch64',
  guests: [
    { arch: 'aarch64', binary: '/q/a', accelerators: ['hvf', 'tcg'], native: true },
    { arch: 'x86_64', binary: '/q/x', accelerators: ['tcg'], native: false },
  ],
} as unknown as HostInfo_Serialize

describe('vmSpeed', () => {
  it('uses the live accelerator when QEMU runs', () => {
    const s = vmSpeed('x86_64', 'auto', host, { accel: 'tcg', native: false, reason: 'Emulated.' })
    expect(s).toEqual({ native: false, label: 'Emulated', reason: 'Emulated. (TCG)' })
  })

  it('predicts native for a host-arch guest', () => {
    const s = vmSpeed('aarch64', 'auto', host, null)
    expect(s.native).toBe(true)
    expect(s.label).toBe('Native')
    expect(s.reason).toContain('HVF')
  })

  it('predicts emulation for a foreign arch or a TCG preference', () => {
    expect(vmSpeed('x86_64', 'auto', host, null)).toMatchObject({
      native: false,
      label: 'Emulated',
    })
    expect(vmSpeed('aarch64', 'tcg', host, null)).toMatchObject({
      native: false,
      label: 'Emulated',
    })
  })

  it('flags configurations that cannot start', () => {
    expect(vmSpeed('x86_64', 'native', host, null)).toMatchObject({
      native: null,
      label: 'Needs hypervisor',
    })
    const noX86 = { ...host, guests: [host.guests[0]] } as HostInfo_Serialize
    expect(vmSpeed('x86_64', 'auto', noX86, null)).toMatchObject({ label: 'Unavailable' })
  })

  it('waits for host detection', () => {
    expect(vmSpeed('aarch64', 'auto', null, null)).toMatchObject({
      native: null,
      label: 'Checking…',
    })
  })
})
