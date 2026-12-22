/** True on macOS (the overlay title bar puts the traffic lights over the sidebar). */
export function isMac(): boolean {
  return typeof navigator !== 'undefined' && /Mac/i.test(navigator.userAgent)
}
