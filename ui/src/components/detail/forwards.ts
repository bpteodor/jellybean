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

/** The port forwards of the VM's NAT cards (the only ones that forward), in config order. */
export function forwardRows(nets: NetworkConfig_Serialize[]): ForwardRow[] {
  return nets
    .filter((net) => net.mode === 'user')
    .flatMap((net) => net.port_forwards)
    .map((f) => ({
      key: `${f.protocol}:${f.host_port}`,
      text: `localhost:${f.host_port} → ${f.guest_port}`,
      protocol: f.protocol.toUpperCase(),
      hint:
        f.protocol === 'tcp' && f.guest_port === 22
          ? `ssh -p ${f.host_port} <user>@localhost`
          : `Port ${f.host_port} on this Mac reaches port ${f.guest_port} in the guest.`,
    }))
}
