import type { NetworkConfig_Serialize, NetworkMode, VmnetInfo_Serialize } from '../../bindings'
import type { Option } from './options'

/** Every network mode with its label, as the settings and the VM page show it. */
export const NETWORK_LABELS: Record<NetworkMode, string> = {
  user: 'Shared (NAT)',
  vmnet_shared: 'vmnet shared (experimental)',
  vmnet_bridged: 'vmnet bridged (experimental)',
  none: 'No network',
}

export function isVmnet(mode: NetworkMode): boolean {
  return mode === 'vmnet_shared' || mode === 'vmnet_bridged'
}

/**
 * The modes to offer: the vmnet ones only with the experimental switch on, or when the VM
 * already uses one (so its setting still shows).
 */
export function networkOptions(experimental: boolean, current: NetworkMode): Option[] {
  const modes: NetworkMode[] = ['user']
  if (experimental || isVmnet(current)) modes.push('vmnet_shared', 'vmnet_bridged')
  modes.push('none')
  return modes.map((value) => ({ value, label: NETWORK_LABELS[value] }))
}

/** What the guest gets in each mode (the hint under the select). */
export function networkHint(mode: NetworkMode): string {
  switch (mode) {
    case 'user':
      return 'The guest reaches the internet through your Mac. Use port forwards to reach it.'
    case 'vmnet_shared':
      return 'The guest gets its own address on a private network your Mac can reach (192.168.105.x).'
    case 'vmnet_bridged':
      return 'The guest joins your Mac’s network like another computer and gets an address from your router.'
    case 'none':
      return 'The guest has no network card.'
  }
}

/** Whether socket_vmnet is ready for `net`, and the Terminal commands that set it up if not. */
export interface VmnetStatus {
  ready: boolean
  /** The socket in use, or where it is expected. */
  socket: string
  /** One command per line; empty when ready. */
  setup: string[]
}

const DEFAULT_RUN_DIR = '/opt/homebrew/var/run'

/** null for the modes that don't use socket_vmnet. */
export function vmnetStatus(
  net: NetworkConfig_Serialize,
  info: VmnetInfo_Serialize | null,
): VmnetStatus | null {
  if (net.mode === 'vmnet_shared') {
    const socket = info?.shared ?? null
    return {
      ready: socket !== null,
      socket: socket ?? `${DEFAULT_RUN_DIR}/socket_vmnet`,
      setup: socket ? [] : ['brew install socket_vmnet', 'sudo brew services start socket_vmnet'],
    }
  }
  if (net.mode === 'vmnet_bridged') {
    const iface = net.bridge_interface ?? ''
    const found = info?.bridged.find((b) => b.interface === iface)
    const path = found?.socket ?? `${DEFAULT_RUN_DIR}/socket_vmnet.bridged.${iface || 'en0'}`
    return {
      ready: !!found,
      socket: path,
      setup: found
        ? []
        : [
            'brew install socket_vmnet',
            `sudo "$(brew --prefix)/opt/socket_vmnet/bin/socket_vmnet" --vmnet-mode=bridged --vmnet-interface=${iface || 'en0'} "${path}"`,
          ],
    }
  }
  return null
}
