import { defineStore } from 'pinia'
import { call, toApiError } from '../api'
import {
  commands,
  events,
  type LibraryMovePlan,
  type Preferences_Serialize,
  type Theme,
} from '../bindings'

export type Preferences = Preferences_Serialize

/** Puts `theme` on the document: `system` follows macOS, the others force a scheme. */
export function applyTheme(theme: Theme) {
  const root = document.documentElement
  if (theme === 'system') delete root.dataset.theme
  else root.dataset.theme = theme
}

/** The app's preferences (Preferences window), shared by every window for the theme. */
export const usePrefsStore = defineStore('prefs', {
  state: () => ({
    prefs: null as Preferences | null,
    defaultLibrary: null as string | null,
    /** The last save's error, shown in the window. */
    error: null as string | null,
    unlisten: null as (() => void) | null,
  }),
  getters: {
    theme: (state): Theme => state.prefs?.theme ?? 'system',
    /** The library folder in use. */
    libraryDir: (state): string | null => state.prefs?.library_dir ?? state.defaultLibrary,
    usesDefaultLibrary: (state): boolean => !state.prefs?.library_dir,
  },
  actions: {
    /** Loads the preferences, applies the theme and follows changes from other windows. */
    async init() {
      await this.load()
      if (this.unlisten) return
      try {
        this.unlisten = await events.preferencesChanged.listen((e) =>
          this.setLocal(e.payload.prefs),
        )
      } catch {
        // Not in Tauri (tests, browser preview).
      }
    },
    async load() {
      try {
        const [prefs, defaultLibrary] = await Promise.all([
          call(commands.getPreferences),
          call(commands.defaultLibraryDir),
        ])
        this.defaultLibrary = defaultLibrary
        this.setLocal(prefs)
      } catch (error) {
        console.error('get_preferences failed', error)
      }
    },
    setLocal(prefs: Preferences) {
      this.prefs = prefs
      applyTheme(prefs.theme)
    },
    /** Saves `change` on top of the current preferences. Resolves false (with `error`) on failure. */
    async update(change: Partial<Preferences>): Promise<boolean> {
      if (!this.prefs) return false
      try {
        this.setLocal(await call(commands.setPreferences, { ...this.prefs, ...change }))
        this.error = null
        return true
      } catch (error) {
        this.error = toApiError(error).message
        return false
      }
    },
    async planMove(to: string): Promise<LibraryMovePlan> {
      return call(commands.planLibraryMove, to)
    },
    /** Moves the library; the caller tracks progress with `opId`. */
    async moveLibrary(opId: string, to: string) {
      this.setLocal(await call(commands.moveLibrary, opId, to))
    },
  },
})
