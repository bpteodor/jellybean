import { defineStore } from 'pinia'
import { call, toApiError } from '../api'
import {
  commands,
  type HostInterface_Serialize,
  type NetworkConfig_Serialize,
  type VmnetDesired,
  type VmnetInfo_Serialize,
  type VmnetServiceStatus_Serialize,
} from '../bindings'
import { useVmsStore } from './vms'

/** A network a VM's card needs: `shared` or a bridged interface (`en0`). */
export interface NetworkNeed {
  key: string
  title: string
}

/** The network a card needs, or null for a NAT card. */
export function needOf(net: NetworkConfig_Serialize): NetworkNeed | null {
  if (net.mode === 'vmnet_shared') return { key: 'shared', title: 'Shared network' }
  if (net.mode === 'vmnet_bridged') {
    const iface = net.bridge_interface || 'en0'
    return { key: iface, title: `Bridged to ${iface}` }
  }
  return null
}

/** The networks `nets` need that have no socket in `info`, without repeats. */
export function missingNetworks(
  nets: NetworkConfig_Serialize[],
  info: VmnetInfo_Serialize,
): NetworkNeed[] {
  const out: NetworkNeed[] = []
  for (const net of nets) {
    const need = needOf(net)
    if (!need || out.some((n) => n.key === need.key)) continue
    const ready =
      need.key === 'shared' ? !!info.shared : info.bridged.some((b) => b.interface === need.key)
    if (!ready) out.push(need)
  }
  return out
}

/** Settles the open "set up networks" request (see `ensureFor`). */
let settleSetup: ((go: boolean) => void) | null = null

export type VmnetStatus = VmnetServiceStatus_Serialize

/** One row of Preferences → Network: the shared network or a bridged interface. */
export interface NetworkRow {
  /** `shared` or the interface, e.g. `en0`. */
  key: string
  title: string
  detail: string
  /** A daemon for it is installed. */
  installed: boolean
  /** Its daemon answers. */
  running: boolean
  /** It can be switched on (an interface vmnet can bridge to now, or one already on). */
  available: boolean
}

/** What is installed now, as a wish (`VmnetServiceStatus::desired` in jellybean-core). */
export function installedDesired(status: VmnetStatus): VmnetDesired {
  return {
    shared: status.daemons.some((d) => !d.interface),
    bridged: status.daemons.flatMap((d) => (d.interface ? [d.interface] : [])).sort(),
  }
}

export function sameDesired(a: VmnetDesired, b: VmnetDesired): boolean {
  return a.shared === b.shared && [...a.bridged].sort().join() === [...b.bridged].sort().join()
}

function interfaceTitle(i: HostInterface_Serialize): string {
  // Some port names carry the device already: "Ethernet Adapter (en3)".
  return i.name.includes(i.device) ? i.name : `${i.name} (${i.device})`
}

/** The rows to show: Shared, then every interface offered or already bridged. */
export function networkRows(status: VmnetStatus): NetworkRow[] {
  const daemon = (iface: string | null) =>
    status.daemons.find((d) => (d.interface ?? null) === iface)
  const shared = daemon(null)
  const rows: NetworkRow[] = [
    {
      key: 'shared',
      title: 'Shared network',
      detail:
        'A private network (192.168.107.x) with internet access; your Mac can reach the guest.',
      installed: !!shared,
      running: !!shared?.running,
      available: true,
    },
  ]
  for (const i of status.interfaces) {
    const d = daemon(i.device)
    rows.push({
      key: i.device,
      title: `Bridged to ${interfaceTitle(i)}`,
      detail: i.bridgeable
        ? i.ipv4
          ? `The guest joins the network your Mac is on (${i.ipv4}).`
          : 'The guest joins this network.'
        : 'Not connected.',
      installed: !!d,
      running: !!d?.running,
      available: i.bridgeable || !!d,
    })
  }
  // A bridged network whose interface is gone (unplugged adapter): still listed, to turn off.
  for (const d of status.daemons) {
    if (d.interface && !status.interfaces.some((i) => i.device === d.interface))
      rows.push({
        key: d.interface,
        title: `Bridged to ${d.interface}`,
        detail: 'This interface is not on your Mac right now.',
        installed: true,
        running: d.running,
        available: true,
      })
  }
  return rows
}

/**
 * Preferences → Network: Jellybean's vmnet daemons (Shared and Bridged networks). Changes go
 * through `vmnet_apply`, which shows macOS's administrator password dialog once.
 */
export const useNetworkStore = defineStore('network', {
  state: () => ({
    status: null as VmnetStatus | null,
    loading: false,
    /** What runs now: '' (nothing), 'apply' (password dialog / daemons starting), 'install'. */
    busy: '' as '' | 'apply' | 'install',
    error: null as string | null,
    /** A short note about the last change, e.g. that it was cancelled. */
    notice: null as string | null,
    /** The open "set up networks before starting" dialog, if any. */
    setup: null as { vmName: string; needs: NetworkNeed[] } | null,
  }),
  getters: {
    installed: (state): VmnetDesired =>
      state.status ? installedDesired(state.status) : { shared: false, bridged: [] },
    /** socket_vmnet is available to install from (Homebrew) or already installed. */
    binaryReady: (state): boolean =>
      !!state.status && (!!state.status.homebrew_binary || !!state.status.installed_version),
    rows: (state): NetworkRow[] => (state.status ? networkRows(state.status) : []),
  },
  actions: {
    async load() {
      this.loading = true
      try {
        this.status = await call(commands.vmnetStatus)
        this.error = null
      } catch (e) {
        this.error = toApiError(e).message
      } finally {
        this.loading = false
      }
    },
    /**
     * Makes the installed networks match `desired` (one password dialog). Resolves to true when
     * it changed something. VM settings see the new networks at once (host info is reloaded).
     */
    async apply(desired: VmnetDesired): Promise<boolean> {
      if (this.busy) return false
      this.busy = 'apply'
      this.error = null
      this.notice = null
      try {
        const res = await call(commands.vmnetApply, desired)
        this.status = res.status
        if (res.cancelled) {
          this.notice = 'Cancelled: nothing was changed.'
          return false
        }
        const down = res.status.daemons.filter((d) => !d.running)
        if (down.length)
          this.error = `Set up, but not answering yet: ${down.map((d) => d.label).join(', ')}. Check again in a moment.`
        void useVmsStore().loadHost()
        return true
      } catch (e) {
        this.error = toApiError(e).message
        return false
      } finally {
        this.busy = ''
      }
    },
    /**
     * Turns networks on (`shared` or interfaces), keeping the others: installs socket_vmnet with
     * Homebrew first if needed, then one password dialog. True when they are set up.
     */
    async enable(keys: string[]): Promise<boolean> {
      await this.load()
      if (!this.status) return false
      if (!this.binaryReady) {
        if (!this.status.brew) {
          this.error =
            'socket_vmnet is needed and comes from Homebrew. Install Homebrew (brew.sh) first.'
          return false
        }
        await this.installBinary()
        if (!this.binaryReady) return false
      }
      const want = { shared: this.installed.shared, bridged: [...this.installed.bridged] }
      for (const key of keys) {
        if (key === 'shared') want.shared = true
        else if (!want.bridged.includes(key)) want.bridged.push(key)
      }
      if (sameDesired(want, this.installed)) return true
      return this.apply(want)
    },
    /**
     * Before starting a VM: when a Shared or Bridged card's network isn't set up, asks (dialog)
     * whether to set it up now. Resolves to true when the VM can start.
     */
    async ensureFor(vmName: string, nets: NetworkConfig_Serialize[]): Promise<boolean> {
      if (!nets.some((n) => needOf(n))) return true
      let missing: NetworkNeed[]
      try {
        missing = missingNetworks(nets, await call(commands.vmnetSockets))
      } catch {
        return true // The start reports the problem itself.
      }
      if (!missing.length) return true
      // Whether socket_vmnet must be installed first shows in the dialog.
      await this.load()
      this.error = null
      this.notice = null
      settleSetup?.(false)
      this.setup = { vmName, needs: missing }
      const go = await new Promise<boolean>((resolve) => (settleSetup = resolve))
      return go
    },
    /** The dialog's "Set up and start": sets the networks up, then lets the start go on. */
    async confirmSetup() {
      if (!this.setup) return
      const ok = await this.enable(this.setup.needs.map((n) => n.key))
      if (!ok) return // Stays open with the error or the "cancelled" note.
      this.setup = null
      settleSetup?.(true)
      settleSetup = null
    },
    cancelSetup() {
      this.setup = null
      settleSetup?.(false)
      settleSetup = null
    },
    async removeAll(): Promise<boolean> {
      return this.apply({ shared: false, bridged: [] })
    },
    async installBinary() {
      if (this.busy) return
      this.busy = 'install'
      this.error = null
      try {
        this.status = await call(commands.vmnetInstallBinary)
      } catch (e) {
        this.error = toApiError(e).message
      } finally {
        this.busy = ''
      }
    },
  },
})
