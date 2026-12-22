import type { AccelChoice, AccelPref, Arch, HostInfo_Serialize } from '../../bindings'

export interface Speed {
  /** null = can't tell yet (host not detected) or the VM can't start as configured. */
  native: boolean | null
  label: string
  reason: string
}

const ARCH_NAME: Record<Arch, string> = { aarch64: 'ARM', x86_64: 'x86_64' }

/**
 * How the VM runs: from the live accelerator when QEMU runs, else predicted from host detection and
 * the VM's accelerator preference (the same rule the backend applies when starting).
 */
export function vmSpeed(
  arch: Arch,
  pref: AccelPref,
  host: HostInfo_Serialize | null,
  live: AccelChoice | null,
): Speed {
  if (live) {
    return {
      native: live.native,
      label: live.native ? 'Native' : 'Emulated',
      reason: `${live.reason} (${live.accel.toUpperCase()})`,
    }
  }
  if (!host) return { native: null, label: 'Checking…', reason: 'Checking what this Mac can run.' }
  const guest = host.guests.find((g) => g.arch === arch)
  const hostName = host.host_arch ? ARCH_NAME[host.host_arch] : 'this'
  if (!guest?.binary) {
    return {
      native: null,
      label: 'Unavailable',
      reason: `qemu-system-${arch} is not installed, so ${ARCH_NAME[arch]} VMs can't start.`,
    }
  }
  if (pref === 'tcg') {
    return {
      native: false,
      label: 'Emulated',
      reason: 'This VM is set to always emulate (TCG), which is slower than the hypervisor.',
    }
  }
  if (guest.native) {
    const hv = guest.accelerators.find((a) => a !== 'tcg')
    return {
      native: true,
      label: 'Native',
      reason: `${ARCH_NAME[arch]} guest on an ${hostName} host: runs on the hypervisor${hv ? ` (${hv.toUpperCase()})` : ''} at near-native speed.`,
    }
  }
  if (pref === 'native') {
    return {
      native: null,
      label: 'Needs hypervisor',
      reason: `This VM requires the hypervisor, but ${ARCH_NAME[arch]} guests can't use it on an ${hostName} host. It won't start.`,
    }
  }
  return {
    native: false,
    label: 'Emulated',
    reason: `${ARCH_NAME[arch]} guest on an ${hostName} host: every instruction is emulated (TCG), so expect it to be several times slower.`,
  }
}
