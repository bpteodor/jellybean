import { defineStore } from 'pinia'
import { call, toApiError } from '../api'
import { commands } from '../bindings'
import { windowLabel } from '../platform'
import { useToastsStore } from './toasts'
import { useWizardStore } from './wizard'
import type { VmSort } from '../components/sidebar/vmListModel'

export const SIDEBAR_MIN = 200
export const SIDEBAR_MAX = 360
export const SIDEBAR_DEFAULT = 248
/** Below this window width the sidebar collapses and opens as an overlay on demand. */
export const NARROW_BELOW = 700
const STORAGE_KEY = 'jellybean.sidebarWidth'
const SORT_KEY = 'jellybean.vmSort'
const SORTS: readonly VmSort[] = ['name', 'lastUsed', 'status']
const EXPERIMENTAL_NET_KEY = 'jellybean.experimentalNetworking'
const SIDEBAR_HIDDEN_KEY = 'jellybean.sidebarHidden'

function loadFlag(key: string): boolean {
  try {
    return localStorage.getItem(key) === 'true'
  } catch {
    return false
  }
}

function loadSort(): VmSort {
  try {
    const raw = localStorage.getItem(SORT_KEY)
    return SORTS.includes(raw as VmSort) ? (raw as VmSort) : 'name'
  } catch {
    return 'name'
  }
}

/** The tabs of a VM's page, in order. */
export type DetailTab = 'overview' | 'settings' | 'snapshots' | 'serial' | 'screen' | 'logs'
export const DETAIL_TABS: { id: DetailTab; label: string }[] = [
  { id: 'overview', label: 'Overview' },
  { id: 'settings', label: 'Settings' },
  { id: 'snapshots', label: 'Snapshots' },
  { id: 'serial', label: 'Serial' },
  { id: 'screen', label: 'Screen' },
  { id: 'logs', label: 'Logs' },
]

export function clampSidebar(width: number): number {
  if (!Number.isFinite(width)) return SIDEBAR_DEFAULT
  return Math.round(Math.min(SIDEBAR_MAX, Math.max(SIDEBAR_MIN, width)))
}

function loadWidth(): number {
  try {
    const raw = localStorage.getItem(STORAGE_KEY)
    return raw === null ? SIDEBAR_DEFAULT : clampSidebar(Number(raw))
  } catch {
    return SIDEBAR_DEFAULT
  }
}

/** Window layout: sidebar width (persisted) and the narrow-window collapse. */
export const useLayoutStore = defineStore('layout', {
  state: () => ({
    sidebarWidth: loadWidth(),
    windowWidth: typeof window === 'undefined' ? 1100 : window.innerWidth,
    /** In a narrow window: whether the sidebar overlay is shown. */
    overlayOpen: false,
    /** In a wide window: the sidebar was hidden with View → Toggle Sidebar (persisted). */
    sidebarHidden: loadFlag(SIDEBAR_HIDDEN_KEY),
    /** Sidebar VM list: sort order (persisted) and search text. */
    vmSort: loadSort(),
    vmQuery: '',
    /** Settings → Network offers the experimental vmnet modes (persisted). */
    experimentalNetworking: loadFlag(EXPERIMENTAL_NET_KEY),
    /** The open tab of the VM page. */
    detailTab: 'overview' as DetailTab,
    /** A VM page the main window should go to (set by `openSettings`; App routes and clears). */
    pendingVmPage: null as string | null,
    /** App-level dialogs. */
    hostOpen: false,
    prefsOpen: false,
    /** The VM the Clone dialog copies (null = closed). */
    cloneVmId: null as string | null,
  }),
  getters: {
    narrow: (state): boolean => state.windowWidth < NARROW_BELOW,
    /** The New VM wizard is open. */
    newVmOpen(): boolean {
      return useWizardStore().open
    },
    sidebarVisible(): boolean {
      return this.narrow ? this.overlayOpen : !this.sidebarHidden
    },
  },
  actions: {
    setSidebarWidth(width: number) {
      this.sidebarWidth = clampSidebar(width)
      try {
        localStorage.setItem(STORAGE_KEY, String(this.sidebarWidth))
      } catch {
        // Storage unavailable: the width just isn't remembered.
      }
    },
    setWindowWidth(width: number) {
      this.windowWidth = width
      if (!this.narrow) this.overlayOpen = false
    },
    setVmSort(sort: VmSort) {
      this.vmSort = sort
      try {
        localStorage.setItem(SORT_KEY, sort)
      } catch {
        // not remembered
      }
    },
    setVmQuery(query: string) {
      this.vmQuery = query
    },
    /** Shows or hides the sidebar (the overlay, in a narrow window). */
    toggleSidebar() {
      if (this.narrow) {
        this.toggleOverlay()
        return
      }
      this.sidebarHidden = !this.sidebarHidden
      try {
        localStorage.setItem(SIDEBAR_HIDDEN_KEY, String(this.sidebarHidden))
      } catch {
        // not remembered
      }
    },
    setExperimentalNetworking(on: boolean) {
      this.experimentalNetworking = on
      try {
        localStorage.setItem(EXPERIMENTAL_NET_KEY, String(on))
      } catch {
        // not remembered
      }
    },
    /** Opens a fresh New VM wizard (or closes it, dropping the draft). */
    openNewVm(open = true) {
      const wizard = useWizardStore()
      if (open) wizard.start()
      else wizard.close()
    },
    clearPendingVmPage() {
      this.pendingVmPage = null
    },
    setDetailTab(tab: DetailTab) {
      this.detailTab = tab
    },
    /**
     * Shows the Settings tab of VM `id`'s page. From a console window, the main window
     * comes to the front and shows it.
     */
    async openSettings(id: string | null) {
      if (!id) return
      if (windowLabel() === 'main') {
        this.detailTab = 'settings'
        this.pendingVmPage = id
        return
      }
      try {
        await call(commands.openVmSettings, id)
      } catch (error) {
        useToastsStore().push({
          kind: 'error',
          title: "Couldn't open the settings",
          message: toApiError(error).message,
        })
      }
    },
    /** Opens the console window (the screen) of VM `id`, or brings it to the front. */
    async openConsole(id: string | null) {
      if (!id) return
      try {
        await call(commands.openVmConsole, id)
      } catch (error) {
        useToastsStore().push({
          kind: 'error',
          title: "Couldn't open the console",
          message: toApiError(error).message,
        })
      }
    },
    openClone(id: string | null) {
      this.cloneVmId = id
    },
    openHost(open = true) {
      this.hostOpen = open
    },
    openPrefs(open = true) {
      this.prefsOpen = open
    },
    toggleOverlay(open?: boolean) {
      this.overlayOpen = open ?? !this.overlayOpen
    },
  },
})
