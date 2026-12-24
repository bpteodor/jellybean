import { describe, expect, it } from 'vitest'
import type { NetworkConfig_Serialize } from '../bindings'
import {
  cardLabel,
  defaultNicModel,
  networkOptions,
  vmnetStatus,
} from '../components/settings/network'

const net = (over: Partial<NetworkConfig_Serialize>): NetworkConfig_Serialize => ({
  mode: 'user',
  nic_model: 'virtio-net-pci',
  mac: '52:54:00:00:00:01',
  port_forwards: [],
  ...over,
})

describe('network options', () => {
  it('always offers every mode, vmnet included', () => {
    expect(networkOptions().map((x) => x.value)).toEqual(['user', 'vmnet_shared', 'vmnet_bridged'])
  })

  it('labels a card in one line', () => {
    expect(cardLabel(net({}))).toBe('NAT')
    expect(cardLabel(net({ mode: 'vmnet_shared' }))).toBe('Shared (vmnet)')
    expect(cardLabel(net({ mode: 'vmnet_bridged', bridge_interface: 'en0' }))).toBe('Bridged (en0)')
    expect(defaultNicModel('x86_64', 'windows')).toBe('e1000e')
    expect(defaultNicModel('aarch64', 'windows')).toBe('virtio-net-pci')
  })

  it('reports whether socket_vmnet is ready', () => {
    expect(vmnetStatus(net({}), null)).toBeNull()
    const missing = vmnetStatus(net({ mode: 'vmnet_shared' }), { shared: null, bridged: [] })!
    expect(missing.ready).toBe(false)
    expect(missing.socket).toBe('/opt/homebrew/var/run/socket_vmnet')
    expect(missing.setup).toEqual([
      'brew install socket_vmnet',
      'sudo brew services start socket_vmnet',
    ])
    const ready = vmnetStatus(net({ mode: 'vmnet_shared' }), {
      shared: '/usr/local/var/run/socket_vmnet',
      bridged: [],
    })!
    expect(ready).toEqual({ ready: true, socket: '/usr/local/var/run/socket_vmnet', setup: [] })
    const bridged = vmnetStatus(net({ mode: 'vmnet_bridged', bridge_interface: 'en1' }), {
      shared: null,
      bridged: [{ interface: 'en0', socket: '/x/socket_vmnet.bridged.en0' }],
    })!
    expect(bridged.ready).toBe(false)
    expect(bridged.setup[1]).toContain('--vmnet-interface=en1')
  })
})
