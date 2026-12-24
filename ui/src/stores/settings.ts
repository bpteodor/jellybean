import { defineStore } from 'pinia'
import { toApiError } from '../api'
import type { DriveInterface, VmConfig_Serialize } from '../bindings'
import { defaultNicModel, MAX_NETWORKS } from '../components/settings/network'
import { isActive, useVmsStore } from './vms'

export type SettingsTab =
  'general' | 'system' | 'boot' | 'drives' | 'display' | 'network' | 'sharing' | 'advanced'

export const SETTINGS_TABS: { id: SettingsTab; label: string }[] = [
  { id: 'general', label: 'General' },
  { id: 'system', label: 'System' },
  { id: 'boot', label: 'Boot' },
  { id: 'drives', label: 'Drives' },
  { id: 'display', label: 'Display' },
  { id: 'network', label: 'Network' },
  { id: 'sharing', label: 'Sharing' },
  { id: 'advanced', label: 'Advanced' },
]

/** Mount tags the guest uses for a shared folder (9p allows up to 31 bytes). */
const TAG_RE = /^[A-Za-z0-9_-]{1,31}$/

/** A tag for `path`: its folder name, cleaned up and made unique among `taken`. */
export function tagFor(path: string, taken: string[]): string {
  const base =
    (path.split(/[\\/]/).filter(Boolean).pop() ?? 'share')
      .toLowerCase()
      .replace(/[^a-z0-9_-]+/g, '-')
      .replace(/^-+|-+$/g, '')
      .slice(0, 28) || 'share'
  let tag = base
  for (let n = 2; taken.includes(tag); n++) tag = `${base}-${n}`
  return tag
}

/** A random locally administered MAC in QEMU's 52:54:00 range. */
export function randomMac(random: (n: number) => Uint8Array = defaultRandom): string {
  const bytes = random(3)
  return ['52', '54', '00', ...[...bytes].map((b) => b.toString(16).padStart(2, '0'))].join(':')
}

function defaultRandom(n: number): Uint8Array {
  const bytes = new Uint8Array(n)
  globalThis.crypto.getRandomValues(bytes)
  return bytes
}

function validPort(port: number): boolean {
  return Number.isInteger(port) && port >= 1 && port <= 65535
}

function copy(config: VmConfig_Serialize): VmConfig_Serialize {
  return JSON.parse(JSON.stringify(config)) as VmConfig_Serialize
}

/**
 * The settings editor of one VM (the Settings tab of its page): a draft of its config, compared with
 * the saved one. The name is edited apart from the rest because renaming moves the folder.
 */
export const useSettingsStore = defineStore('settings', {
  state: () => ({
    vmId: null as string | null,
    tab: 'general' as SettingsTab,
    /** The saved config, as last loaded or saved. */
    saved: null as VmConfig_Serialize | null,
    draft: null as VmConfig_Serialize | null,
    name: '',
    saving: false,
    error: null as string | null,
  }),
  getters: {
    /** The VM runs (or is starting / stopping): its hardware can't change now. */
    locked(): boolean {
      return this.vmId !== null && isActive(useVmsStore().runOf(this.vmId).state.state)
    },
    /** The VM is gone (deleted, or its bundle can't be read). */
    missing(): boolean {
      return useVmsStore().loaded && this.saved === null
    },
    /** Something besides the notes changed (refused while the VM runs). */
    hardwareChanged(): boolean {
      if (!this.draft || !this.saved) return false
      return (
        JSON.stringify({ ...this.draft, notes: '' }) !==
        JSON.stringify({ ...this.saved, notes: '' })
      )
    },
    notesChanged(): boolean {
      return !!this.draft && !!this.saved && this.draft.notes !== this.saved.notes
    },
    configChanged(): boolean {
      return this.hardwareChanged || this.notesChanged
    },
    nameChanged(): boolean {
      return !!this.saved && this.name.trim() !== this.saved.name
    },
    dirty(): boolean {
      return this.configChanged || this.nameChanged
    },
    /**
     * Why disks can't be added, removed or resized now (they change files at once, so the
     * VM must be stopped and the draft saved first); '' when they can.
     */
    diskChangesBlocked(): string {
      if (this.locked) return 'Shut the VM down to change its disks.'
      if (this.dirty) return 'Save or revert your changes first.'
      return ''
    },
    /**
     * Problems that block saving, keyed by field: `forward-<card>-<i>` (a port forward),
     * `mac-<card>` (a card's MAC address) and `share-<i>` (a shared folder's tag).
     */
    issues(): Record<string, string> {
      const d = this.draft
      const out: Record<string, string> = {}
      if (!d) return out
      const seen = new Set<string>()
      const macs = new Set<string>()
      d.networks.forEach((net, card) => {
        const mac = net.mac.toLowerCase()
        if (macs.has(mac)) out[`mac-${card}`] = 'Another card has the same MAC address.'
        macs.add(mac)
        // Only NAT cards forward ports; a vmnet card keeps its (unused) list.
        if (net.mode !== 'user') return
        net.port_forwards.forEach((f, i) => {
          const key = `${f.protocol}:${f.host_port}`
          if (!validPort(f.host_port) || !validPort(f.guest_port))
            out[`forward-${card}-${i}`] = 'Ports go from 1 to 65535.'
          else if (seen.has(key))
            out[`forward-${card}-${i}`] =
              `Host port ${f.host_port} (${f.protocol.toUpperCase()}) is used twice.`
          seen.add(key)
        })
      })
      if (!this.name.trim()) out.name = 'Give the VM a name.'
      const tags = new Set<string>()
      d.shared_dirs.forEach((dir, i) => {
        if (!TAG_RE.test(dir.tag)) out[`share-${i}`] = 'Use 1–31 letters, digits, - or _.'
        else if (tags.has(dir.tag)) out[`share-${i}`] = `The tag "${dir.tag}" is used twice.`
        tags.add(dir.tag)
      })
      return out
    },
    /** The tabs whose settings differ from the saved ones (marked in the tab list). */
    changedTabs(): SettingsTab[] {
      const d = this.draft
      const v = this.saved
      if (!d || !v) return []
      const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b)
      const { firmware: f1, ...sys1 } = d.system
      const { firmware: f2, ...sys2 } = v.system
      const pick = (c: VmConfig_Serialize) => ({ os: c.os, icon: c.icon, notes: c.notes })
      const order = (c: VmConfig_Serialize) => c.drives.map((x) => x.id)
      const byId = (c: VmConfig_Serialize) => [...c.drives].sort((a, b) => a.id.localeCompare(b.id))
      const changed: Record<SettingsTab, boolean> = {
        general: this.nameChanged || !same(pick(d), pick(v)),
        system: !same(sys1, sys2),
        boot: f1 !== f2 || !same(order(d), order(v)),
        drives: !same(byId(d), byId(v)),
        display: !same(d.display, v.display),
        network: !same(d.networks, v.networks),
        sharing: !same(d.shared_dirs, v.shared_dirs),
        advanced: false,
      }
      return SETTINGS_TABS.map((t) => t.id).filter((id) => changed[id])
    },
    /** Notes can be saved any time; everything else only while the VM is stopped. */
    canSave(): boolean {
      if (!this.dirty || this.saving || Object.keys(this.issues).length) return false
      return !this.locked || (!this.hardwareChanged && !this.nameChanged)
    },
  },
  actions: {
    /** Starts editing VM `id`: loads the library if needed and takes its config. */
    async open(id: string) {
      this.vmId = id
      const vms = useVmsStore()
      await vms.ensureLoaded()
      this.revert()
    },
    /** Drops the changes: the draft becomes the saved config again. */
    revert() {
      const config = this.vmId ? useVmsStore().entryOf(this.vmId)?.config : null
      this.saved = config ? copy(config) : null
      this.draft = config ? copy(config) : null
      this.name = config?.name ?? ''
      this.error = null
    },
    /**
     * The library changed elsewhere (e.g. the main window attached an ISO): take the new
     * config when nothing is being edited here.
     */
    refresh() {
      if (!this.dirty && !this.saving) this.revert()
    },
    /** Runs a disk change that acts at once, then takes the new config. */
    async changeDisks(run: (vms: ReturnType<typeof useVmsStore>, id: string) => Promise<unknown>) {
      if (!this.vmId || this.diskChangesBlocked || this.saving) return false
      this.saving = true
      this.error = null
      try {
        await run(useVmsStore(), this.vmId)
        return true
      } catch (error) {
        this.error = toApiError(error).message
        return false
      } finally {
        this.saving = false
        this.revert()
      }
    },
    addDisk(iface: DriveInterface, sizeGib: number) {
      return this.changeDisks((vms, id) => vms.addDisk(id, iface, sizeGib))
    },
    removeDrive(driveId: string) {
      return this.changeDisks((vms, id) => vms.removeDrive(id, driveId))
    },
    resizeDisk(driveId: string, sizeGib: number) {
      return this.changeDisks((vms, id) => vms.resizeDisk(id, driveId, sizeGib))
    },
    /** Moves drive `from` to position `to` (the boot order follows the drive order). */
    moveDrive(from: number, to: number) {
      const drives = this.draft?.drives
      if (!drives || from === to || to < 0 || to >= drives.length) return
      const [drive] = drives.splice(from, 1)
      if (drive) drives.splice(to, 0, drive)
    },
    /** Adds an empty CD drive (or with `iso`): SATA on x86, USB on ARM. */
    addCdrom(iso: string | null = null) {
      const d = this.draft
      if (!d) return
      let n = 0
      while (d.drives.some((x) => x.id === `cd${n}`)) n++
      d.drives.push({
        id: `cd${n}`,
        kind: 'cdrom',
        interface: d.arch === 'x86_64' ? 'sata' : 'usb',
        path: iso,
        read_only: true,
        removable: true,
      })
    },
    /** Removes a CD drive from the draft (disks go through `removeDrive`). */
    removeCdrom(driveId: string) {
      const d = this.draft
      if (d) d.drives = d.drives.filter((x) => !(x.id === driveId && x.kind === 'cdrom'))
    },
    /** Adds a NAT card with a fresh MAC (the model of the first card, else the guest's default). */
    addNetwork() {
      const d = this.draft
      if (!d || d.networks.length >= MAX_NETWORKS) return
      const taken = d.networks.map((n) => n.mac)
      let mac = randomMac()
      while (taken.includes(mac)) mac = randomMac()
      d.networks.push({
        mode: 'user',
        nic_model: d.networks[0]?.nic_model ?? defaultNicModel(d.arch, d.os),
        mac,
        port_forwards: [],
      })
    },
    removeNetwork(card: number) {
      this.draft?.networks.splice(card, 1)
    },
    regenerateMac(card: number) {
      const net = this.draft?.networks[card]
      if (net) net.mac = randomMac()
    },
    addForward(card: number) {
      const d = this.draft
      const forwards = d?.networks[card]?.port_forwards
      if (!d || !forwards) return
      // SSH to the guest on the first host port from 2222 that no card uses.
      const used = d.networks.flatMap((n) => n.port_forwards.map((f) => f.host_port))
      let host = 2222
      while (used.includes(host)) host++
      forwards.push({ protocol: 'tcp', host_port: host, guest_port: 22 })
    },
    removeForward(card: number, index: number) {
      this.draft?.networks[card]?.port_forwards.splice(index, 1)
    },
    addSharedDir(path: string) {
      const dirs = this.draft?.shared_dirs
      if (!dirs) return
      const tag = tagFor(
        path,
        dirs.map((d) => d.tag),
      )
      dirs.push({ host_path: path, tag, read_only: false })
    },
    removeSharedDir(index: number) {
      this.draft?.shared_dirs.splice(index, 1)
    },
    /** Saves the settings, then the name. Returns whether everything was saved. */
    async save(): Promise<boolean> {
      if (!this.draft || !this.vmId || !this.canSave) return false
      const name = this.name.trim()
      if (!name) {
        this.tab = 'general'
        this.error = 'The name must not be empty.'
        return false
      }
      const vms = useVmsStore()
      const id = this.vmId
      this.saving = true
      this.error = null
      try {
        // Settings first (they are validated), then the name, which renames the folder.
        // While the VM runs only the notes can change: they are saved on their own.
        if (this.hardwareChanged) await vms.update(this.draft)
        else if (this.notesChanged) await vms.saveNotes(id, this.draft.notes)
        if (this.nameChanged) await vms.rename(id, name)
        this.saving = false
        this.revert()
        return true
      } catch (error) {
        this.error = toApiError(error).message
        this.saving = false
        return false
      }
    },
  },
})
