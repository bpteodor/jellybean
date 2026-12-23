/** True on macOS (the overlay title bar puts the traffic lights over the sidebar). */
export function isMac(): boolean {
  return typeof navigator !== 'undefined' && /Mac/i.test(navigator.userAgent)
}

/** Label prefix of a VM's settings window (see `src-tauri/src/windows.rs`). */
export const SETTINGS_WINDOW_PREFIX = 'settings-'
/** Label prefix of a VM's console window (its screen). */
export const CONSOLE_WINDOW_PREFIX = 'console-'

interface TauriMetadata {
  __TAURI_INTERNALS__?: { metadata?: { currentWindow?: { label?: string } } }
}

/**
 * This window's Tauri label ("main" outside Tauri). In development, `?window=<label>`
 * overrides it, so a settings window can be previewed in a browser.
 */
export function windowLabel(): string {
  if (typeof window === 'undefined') return 'main'
  if (import.meta.env.DEV) {
    const forced = new URLSearchParams(window.location.search).get('window')
    if (forced) return forced
  }
  return (window as TauriMetadata).__TAURI_INTERNALS__?.metadata?.currentWindow?.label ?? 'main'
}

/** The VM a settings window edits, from its label; null for other windows. */
export function settingsVmIdOf(label: string): string | null {
  return label.startsWith(SETTINGS_WINDOW_PREFIX)
    ? label.slice(SETTINGS_WINDOW_PREFIX.length) || null
    : null
}

/** The VM a console window shows, from its label; null for other windows. */
export function consoleVmIdOf(label: string): string | null {
  return label.startsWith(CONSOLE_WINDOW_PREFIX)
    ? label.slice(CONSOLE_WINDOW_PREFIX.length) || null
    : null
}
