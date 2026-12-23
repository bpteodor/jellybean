import type { NetworkConfig_Serialize } from '../../bindings'

/** A port forward as the detail page lists it. */
export interface ForwardRow {
  key: string
  /** e.g. `localhost:2222 → 22` */
  text: string
  /** `TCP` or `UDP` */
  protocol: string
  /** A command that uses the forward, when there is an obvious one (SSH). */
  hint: string
}

/** The VM's port forwards (none without user-mode networking), in config order. */
export function forwardRows(net: NetworkConfig_Serialize): ForwardRow[] {
  if (net.mode !== 'user') return []
  return net.port_forwards.map((f) => ({
    key: `${f.protocol}:${f.host_port}`,
    text: `localhost:${f.host_port} → ${f.guest_port}`,
    protocol: f.protocol.toUpperCase(),
    hint:
      f.protocol === 'tcp' && f.guest_port === 22
        ? `ssh -p ${f.host_port} <user>@localhost`
        : `Port ${f.host_port} on this Mac reaches port ${f.guest_port} in the guest.`,
  }))
}
