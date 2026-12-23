import { defineStore } from 'pinia'

/** How the guest screen fits the console window. */
export type ScaleMode = 'fit' | 'actual'

export interface ConsolePrefs {
  /** Fit to window (scaled) or 1:1 (scrolls when larger than the window). */
  scale: ScaleMode
  fullscreen: boolean
}

export const DEFAULT_PREFS: ConsolePrefs = { scale: 'fit', fullscreen: false }

const key = (vmId: string) => `jellybean.console.${vmId}`

/** The console prefs remembered for `vmId` (defaults when none or unreadable). */
export function loadPrefs(vmId: string): ConsolePrefs {
  try {
    const raw = JSON.parse(localStorage.getItem(key(vmId)) ?? 'null') as Partial<ConsolePrefs>
    return {
      scale: raw?.scale === 'actual' ? 'actual' : 'fit',
      fullscreen: raw?.fullscreen === true,
    }
  } catch {
    return { ...DEFAULT_PREFS }
  }
}

function savePrefs(vmId: string, prefs: ConsolePrefs) {
  try {
    localStorage.setItem(key(vmId), JSON.stringify(prefs))
  } catch {
    // Storage unavailable: the choice just isn't remembered.
  }
}

/** The console window's view settings, remembered per VM. */
export const useConsoleStore = defineStore('console', {
  state: () => ({
    vmId: '',
    ...DEFAULT_PREFS,
  }),
  actions: {
    /** Loads the remembered settings of `vmId`. */
    load(vmId: string) {
      this.vmId = vmId
      Object.assign(this, loadPrefs(vmId))
    },
    setScale(scale: ScaleMode) {
      this.scale = scale
      this.save()
    },
    setFullscreen(fullscreen: boolean) {
      this.fullscreen = fullscreen
      this.save()
    },
    save() {
      if (this.vmId) savePrefs(this.vmId, { scale: this.scale, fullscreen: this.fullscreen })
    },
  },
})
