import type { SharedNetworkSpec } from './bindings'

/**
 * Shared (vmnet) networks: checks that mirror `check_shared` / `check_shared_all` in
 * jellybean-core's `host::vmnet_service`, so Preferences → Network can explain a problem before
 * the password dialog.
 */

/** The network a Shared card uses when it names none (`DEFAULT_SHARED`). */
export const DEFAULT_SHARED = 'default'

/** `default`: 192.168.107.0/24 (`SharedNetworkSpec::default_network`). */
export function defaultShared(): SharedNetworkSpec {
  return {
    name: DEFAULT_SHARED,
    gateway: '192.168.107.1',
    mask: '255.255.255.0',
    dhcp_end: '192.168.107.254',
  }
}

/** 1–20 of `a-z`, `0-9`, `-`, not starting with `-`. */
export function validSharedName(name: string): boolean {
  return /^[a-z0-9][a-z0-9-]{0,19}$/.test(name)
}

/** The address as a 32-bit number, or null. */
export function parseIpv4(text: string): number | null {
  const parts = text.trim().split('.')
  if (parts.length !== 4) return null
  let n = 0
  for (const p of parts) {
    if (!/^\d{1,3}$/.test(p) || Number(p) > 255) return null
    n = n * 256 + Number(p)
  }
  return n
}

export function formatIpv4(n: number): string {
  return [24, 16, 8, 0].map((s) => (n >>> s) & 255).join('.')
}

function isPrivate(n: number): boolean {
  const a = n >>> 24
  const b = (n >>> 16) & 255
  return a === 10 || (a === 172 && b >= 16 && b <= 31) || (a === 192 && b === 168)
}

/** The prefix length of a contiguous mask, or null. */
function prefixOf(mask: number): number | null {
  for (let p = 0; p <= 32; p++) if (maskOf(p) === mask) return p
  return null
}

function maskOf(prefix: number): number {
  return prefix === 0 ? 0 : (0xffffffff << (32 - prefix)) >>> 0
}

/** `192.168.107.0/24`, or '' when the network is not valid. */
export function subnetText(spec: SharedNetworkSpec): string {
  const gw = parseIpv4(spec.gateway)
  const mask = parseIpv4(spec.mask)
  const prefix = mask === null ? null : prefixOf(mask)
  if (gw === null || mask === null || prefix === null) return ''
  return `${formatIpv4((gw & mask) >>> 0)}/${prefix}`
}

/** What is wrong with one network, or null. */
export function sharedProblem(spec: SharedNetworkSpec): string | null {
  if (!validSharedName(spec.name)) return 'Name: 1–20 lowercase letters, digits and -.'
  const gw = parseIpv4(spec.gateway)
  if (gw === null) return `The gateway "${spec.gateway}" is not an IPv4 address.`
  const mask = parseIpv4(spec.mask)
  if (mask === null) return `The mask "${spec.mask}" is not an IPv4 address.`
  const end = parseIpv4(spec.dhcp_end)
  if (end === null) return `The DHCP end "${spec.dhcp_end}" is not an IPv4 address.`
  const prefix = prefixOf(mask)
  if (prefix === null || prefix < 8 || prefix > 30)
    return `The mask ${spec.mask} is not a subnet mask from /8 to /30.`
  const network = (gw & mask) >>> 0
  const broadcast = (network | ~mask) >>> 0
  if (!isPrivate(gw))
    return `${spec.gateway} is not a private address (10.x, 172.16–31.x or 192.168.x).`
  if (gw === network || gw === broadcast)
    return `The gateway ${spec.gateway} is the subnet's own or broadcast address.`
  if ((end & mask) >>> 0 !== network || end <= gw || end >= broadcast)
    return `The DHCP range must end after the gateway and inside its subnet (before ${formatIpv4(broadcast)}).`
  return null
}

/** Problems by index: each network's own, then repeated names and overlapping subnets. */
export function sharedProblems(specs: SharedNetworkSpec[]): Record<number, string> {
  const out: Record<number, string> = {}
  specs.forEach((spec, i) => {
    const own = sharedProblem(spec)
    if (own) {
      out[i] = own
      return
    }
    for (let j = 0; j < i; j++) {
      const other = specs[j]
      if (out[j]) continue
      if (other.name === spec.name) {
        out[i] = `Another shared network is called "${spec.name}".`
        return
      }
      if (overlap(spec, other)) {
        out[i] = `Overlaps "${other.name}" (${subnetText(other)}). Give each its own subnet.`
        return
      }
    }
  })
  return out
}

function overlap(a: SharedNetworkSpec, b: SharedNetworkSpec): boolean {
  const wider = (parseIpv4(a.mask)! & parseIpv4(b.mask)!) >>> 0
  return (parseIpv4(a.gateway)! & wider) >>> 0 === (parseIpv4(b.gateway)! & wider) >>> 0
}

/**
 * A new network that fits next to `existing`: `default` (192.168.107.0/24) if there is none,
 * else `net2`, `net3`, … on the next free 192.168.x.0/24.
 */
export function nextShared(existing: SharedNetworkSpec[]): SharedNetworkSpec {
  const names = new Set(existing.map((s) => s.name))
  let name = DEFAULT_SHARED
  for (let k = 2; names.has(name); k++) name = `net${k}`
  for (let third = 107; third < 255; third++) {
    const spec = {
      name,
      gateway: `192.168.${third}.1`,
      mask: '255.255.255.0',
      dhcp_end: `192.168.${third}.254`,
    }
    if (!Object.keys(sharedProblems([...existing, spec])).includes(String(existing.length)))
      return spec
  }
  return { ...defaultShared(), name }
}

/** Same networks, in any order. */
export function sameShared(a: SharedNetworkSpec[], b: SharedNetworkSpec[]): boolean {
  const key = (l: SharedNetworkSpec[]) =>
    JSON.stringify(
      [...l].map((s) => [s.name, s.gateway.trim(), s.mask.trim(), s.dhcp_end.trim()]).sort(),
    )
  return key(a) === key(b)
}
