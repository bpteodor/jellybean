// How keys and text reach the guest when they go as characters (X11 keysyms): QEMU turns
// each keysym into the keys that type it on the VM's keyboard layout (`-k`).

import type { KeyboardInput } from '../../bindings'

const XK_SUPER_L = 0xffeb
const XK_SUPER_R = 0xffec
const XK_RETURN = 0xff0d
const XK_TAB = 0xff09

/**
 * What noVNC passes to `sendKey` in each mode. Physical keeps the browser `code`, so noVNC
 * sends a scancode. Characters drops it, so only the keysym goes and QEMU uses the layout.
 * noVNC turns ⌘ into Alt for keysyms (as other Mac VNC clients do); here ⌘ stays Super,
 * as in Physical mode.
 */
export function keyFor(
  mode: KeyboardInput,
  keysym: number,
  code: string | null,
): { keysym: number; code: string | null } {
  if (mode === 'physical') return { keysym, code }
  if (code === 'MetaLeft') return { keysym: XK_SUPER_L, code: null }
  if (code === 'MetaRight') return { keysym: XK_SUPER_R, code: null }
  return { keysym, code: null }
}

/** The keysym that types `char` (one code point), or `null` for none. */
export function keysymFor(char: string): number | null {
  const u = char.codePointAt(0)
  if (u === undefined) return null
  if (char === '\n') return XK_RETURN
  if (char === '\t') return XK_TAB
  if (u < 0x20 || (u >= 0x7f && u < 0xa0)) return null // control characters
  if (u <= 0xff) return u // Latin-1 keysyms are the code points
  if (u === 0x20ac) return 0x20ac // EuroSign
  return 0x01000000 | u // X11's Unicode keysyms
}

/** The keysyms that type `text`, one per character (CR LF and CR count as Return). */
export function keysymsFor(text: string): number[] {
  const out: number[] = []
  for (const char of text.replace(/\r\n?/g, '\n')) {
    const keysym = keysymFor(char)
    if (keysym !== null) out.push(keysym)
  }
  return out
}

/** The most characters Type Clipboard types at once. */
export const MAX_TYPED = 10_000

/**
 * Types `text` with key presses, `delayMs` apart so slow guests (installers, firmware)
 * keep up. Stops when `send` returns false (the connection went away). Returns the number of
 * characters typed.
 */
export async function typeText(
  text: string,
  send: (keysym: number, down: boolean) => boolean,
  delayMs = 8,
): Promise<number> {
  const keysyms = keysymsFor(text).slice(0, MAX_TYPED)
  let typed = 0
  for (const keysym of keysyms) {
    if (!send(keysym, true) || !send(keysym, false)) break
    typed++
    if (delayMs > 0) await new Promise((r) => setTimeout(r, delayMs))
  }
  return typed
}
