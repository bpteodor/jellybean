import { defineStore } from 'pinia'
import { call } from '../api'
import { commands, type Arch, type OsKind, type VmConfig_Serialize } from '../bindings'
import { useVmsStore } from './vms'

export type WizardMode = 'virtualize' | 'emulate'
export type BootKind = 'iso' | 'import' | 'none'
export type WizardStepId = 'mode' | 'os' | 'boot' | 'hardware' | 'storage' | 'sharing' | 'summary'

export const WIZARD_STEPS: { id: WizardStepId; label: string; optional?: boolean }[] = [
  { id: 'mode', label: 'Virtualize or emulate' },
  { id: 'os', label: 'Operating system' },
  { id: 'boot', label: 'Boot media' },
  { id: 'hardware', label: 'CPU & memory' },
  { id: 'storage', label: 'Storage' },
  { id: 'sharing', label: 'Shared folder', optional: true },
  { id: 'summary', label: 'Summary' },
]

/** Smallest memory the wizard offers, in MiB. */
export const MIN_MEMORY_MIB = 512
/** Default size of a new disk, in GiB. */
export const DEFAULT_DISK_GIB = 64
const OS_NAME: Record<OsKind, string> = { linux: 'Linux', windows: 'Windows', other: 'VM' }
const ARCH_NAME: Record<Arch, string> = { aarch64: 'ARM', x86_64: 'x86' }

function otherArch(arch: Arch): Arch {
  return arch === 'aarch64' ? 'x86_64' : 'aarch64'
}

/** The New VM wizard: one draft config, seeded from a preset when the OS is picked. */
export const useWizardStore = defineStore('wizard', {
  state: () => ({
    open: false,
    step: 'mode' as WizardStepId,
    mode: null as WizardMode | null,
    os: null as OsKind | null,
    /** The VM being set up (null until an OS is picked). */
    draft: null as VmConfig_Serialize | null,
    bootKind: 'iso' as BootKind,
    isoPath: null as string | null,
    importPath: null as string | null,
    diskGib: DEFAULT_DISK_GIB,
    sharedDir: null as { path: string; readOnly: boolean } | null,
    /** The user typed a name: stop suggesting one. */
    nameEdited: false,
    /** What the OS preset suggests, shown as marks on the sliders. */
    recommended: null as { cores: number; memoryMib: number } | null,
    loadingPreset: false,
    error: null as string | null,
  }),
  getters: {
    /** The Mac's architecture (ARM on Apple Silicon); aarch64 until host info is known. */
    hostArch(): Arch {
      return useVmsStore().hostInfo?.host_arch ?? 'aarch64'
    },
    /** Virtualize = the host's architecture, emulate = the other one. */
    arch(): Arch | null {
      if (!this.mode) return null
      return this.mode === 'virtualize' ? this.hostArch : otherArch(this.hostArch)
    },
    hostCpus(): number {
      return useVmsStore().hostInfo?.resources.cpu_count ?? 4
    },
    /** 80 % of the Mac's memory: what the backend allows. */
    maxMemoryMib(): number {
      const total = useVmsStore().hostInfo?.resources.memory_mib
      return total ? Math.floor(total * 0.8) : 8192
    },
    /** Free space where VMs are stored, in GiB (null when unknown). */
    freeGib(): number | null {
      const free = useVmsStore().hostInfo?.resources.disk_free_mib
      return free == null ? null : Math.floor(free / 1024)
    },
    /** Something was chosen: closing should ask first. */
    dirty(): boolean {
      return this.mode !== null
    },
    /** Whether each step is complete. */
    valid(): Record<WizardStepId, boolean> {
      const d = this.draft
      const free = this.freeGib
      return {
        mode: this.mode !== null,
        os: d !== null && !this.loadingPreset,
        boot:
          this.bootKind === 'none' ||
          (this.bootKind === 'iso' && !!this.isoPath) ||
          (this.bootKind === 'import' && !!this.importPath),
        hardware:
          !!d &&
          d.system.cores >= 1 &&
          d.system.cores <= this.hostCpus &&
          d.system.memory_mib >= MIN_MEMORY_MIB &&
          d.system.memory_mib <= this.maxMemoryMib,
        storage:
          this.bootKind === 'import' ||
          (this.diskGib >= 1 && (free === null || this.diskGib <= free)),
        sharing: !this.sharedDir || !!this.sharedDir.path,
        summary: !!d && d.name.trim().length > 0,
      }
    },
  },
  actions: {
    /** Opens a fresh wizard. */
    start() {
      this.$reset()
      this.open = true
      void useVmsStore().ensureHost()
    },
    close() {
      this.$reset()
    },
    async chooseMode(mode: WizardMode) {
      if (this.mode === mode) return
      this.mode = mode
      // The preset depends on the architecture: reseed when the OS was already picked.
      if (this.os) await this.chooseOs(this.os, true)
    },
    /** Picks the OS and seeds the draft from its preset (cores, memory, devices, disk size). */
    async chooseOs(os: OsKind, force = false) {
      const arch = this.arch
      if (!arch || (!force && this.os === os && this.draft)) return
      this.os = os
      this.loadingPreset = true
      this.error = null
      try {
        const preset = await call(commands.vmPreset, arch, os)
        const name = this.nameEdited && this.draft ? this.draft.name : this.suggestName(arch, os)
        this.draft = { ...preset.config, name }
        this.recommended = {
          cores: preset.config.system.cores,
          memoryMib: preset.config.system.memory_mib,
        }
        this.diskGib = Math.max(DEFAULT_DISK_GIB, preset.disk_gib)
      } catch (error) {
        this.draft = null
        this.error = (error as { message?: string }).message ?? String(error)
      } finally {
        this.loadingPreset = false
      }
    },
    /** "Linux ARM", then "Linux ARM 2", … avoiding names already in the library. */
    suggestName(arch: Arch, os: OsKind): string {
      const base = `${OS_NAME[os]} ${ARCH_NAME[arch]}`
      const taken = new Set(
        useVmsStore()
          .vms.map((v) => v.config?.name.toLowerCase())
          .filter(Boolean),
      )
      if (!taken.has(base.toLowerCase())) return base
      for (let n = 2; ; n += 1) {
        const candidate = `${base} ${n}`
        if (!taken.has(candidate.toLowerCase())) return candidate
      }
    },
    setName(name: string) {
      if (!this.draft) return
      this.draft.name = name
      this.nameEdited = true
    },
    goTo(step: WizardStepId) {
      this.step = step
    },
  },
})
