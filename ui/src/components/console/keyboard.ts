// How characters reach the guest. QEMU's keymaps say which key, with Shift or AltGr, types
// each character on the guest's layout. QEMU's own keysym lookup picks the key but never adds
// the modifiers, so here the console presses them itself and sends every key as a scancode.

import type { KeymapEntry_Serialize } from '../../bindings'

/** Sends one key event to the guest; `code` (a browser key code) makes it a scancode. */
export type Send = (keysym: number, code: string | null, down: boolean) => void

const XK_RETURN = 0xff0d
const XK_TAB = 0xff09
const XK_SHIFT_L = 0xffe1
const XK_SHIFT_R = 0xffe2
const XK_CONTROL_L = 0xffe3
const XK_CONTROL_R = 0xffe4
const XK_ALT_L = 0xffe9
const XK_SUPER_L = 0xffeb
const XK_SUPER_R = 0xffec
const XK_ISO_LEVEL3_SHIFT = 0xfe03

const SHIFT = { keysym: XK_SHIFT_L, code: 'ShiftLeft' }
const ALTGR = { keysym: XK_ISO_LEVEL3_SHIFT, code: 'AltRight' }
const ALT = { keysym: XK_ALT_L, code: 'AltLeft' }

/** One key on the guest's layout and the modifiers that go with it. */
export interface LayoutKey {
  code: string
  shift: boolean
  altgr: boolean
}

/** The guest's keyboard layout: the key that types each keysym and character. */
export class GuestLayout {
  readonly byKeysym = new Map<number, LayoutKey>()
  readonly byChar = new Map<number, LayoutKey>()

  constructor(entries: KeymapEntry_Serialize[]) {
    const rank = (k: LayoutKey) => Number(k.shift) + 2 * Number(k.altgr)
    const keep = (map: Map<number, LayoutKey>, at: number, key: LayoutKey) => {
      const had = map.get(at)
      if (!had || rank(key) < rank(had)) map.set(at, key)
    }
    for (const e of entries) {
      const key = { code: e.code, shift: e.shift, altgr: e.altgr }
      keep(this.byKeysym, e.keysym, key)
      if (e.char !== null && e.char >= 0x20) keep(this.byChar, e.char, key)
    }
  }

  /** The key for a keysym (noVNC's: legacy, or Unicode `0x01000000 | u`). */
  forKeysym(keysym: number): LayoutKey | undefined {
    const key = this.byKeysym.get(keysym)
    if (key) return key
    if (keysym >>> 24 === 1) return this.byChar.get(keysym & 0xffffff)
    if (keysym >= 0x20 && keysym <= 0xff) return this.byChar.get(keysym)
    return undefined
  }

  /** The key for one character of text (line breaks and tabs included). */
  forChar(char: string): LayoutKey | undefined {
    if (char === '\n') return this.byKeysym.get(XK_RETURN)
    if (char === '\t') return this.byKeysym.get(XK_TAB)
    const u = char.codePointAt(0)
    return u === undefined ? undefined : this.byChar.get(u)
  }
}

/** Presses `key` with its modifiers and releases everything. */
function tap(key: LayoutKey, keysym: number, send: Send) {
  if (key.shift) send(SHIFT.keysym, SHIFT.code, true)
  if (key.altgr) send(ALTGR.keysym, ALTGR.code, true)
  send(keysym, key.code, true)
  send(keysym, key.code, false)
  if (key.altgr) send(ALTGR.keysym, ALTGR.code, false)
  if (key.shift) send(SHIFT.keysym, SHIFT.code, false)
}

/** Keysyms that type something (not function, cursor or modifier keys). */
function isCharacter(keysym: number): boolean {
  return (keysym >= 0x20 && keysym < 0xff00) || keysym >>> 24 === 1
}

/** The Mac modifier keys, and what goes to the guest for each. Option is Alt. */
const MODIFIERS: Record<
  string,
  { keysym: number; code: string; kind: 'shift' | 'ctrl' | 'alt' | 'meta' }
> = {
  ShiftLeft: { keysym: XK_SHIFT_L, code: 'ShiftLeft', kind: 'shift' },
  ShiftRight: { keysym: XK_SHIFT_R, code: 'ShiftRight', kind: 'shift' },
  ControlLeft: { keysym: XK_CONTROL_L, code: 'ControlLeft', kind: 'ctrl' },
  ControlRight: { keysym: XK_CONTROL_R, code: 'ControlRight', kind: 'ctrl' },
  AltLeft: { ...ALT, kind: 'alt' },
  AltRight: { ...ALT, kind: 'alt' },
  MetaLeft: { keysym: XK_SUPER_L, code: 'MetaLeft', kind: 'meta' },
  MetaRight: { keysym: XK_SUPER_R, code: 'MetaRight', kind: 'meta' },
}

/**
 * Characters mode: turns noVNC's key events (`keysym` is the character the Mac typed) into
 * the keys that type it on the guest's layout.
 *
 * - A character key presses the guest's key for that character with the Shift and AltGr it
 *   needs; Shift and Option held on the Mac are lifted for it, as the Mac already used them.
 * - Function, cursor and editing keys, and characters the guest's layout lacks, go by
 *   position with the modifiers held, so Option+Tab is Alt+Tab.
 * - With Ctrl or ⌘ held, a character goes as the guest's key for it, unmodified (shortcuts).
 * - Without a layout (its keymap could not be read), keys go as keysyms for QEMU's lookup.
 */
export class CharacterInput {
  layout: GuestLayout | null = null
  /** Mac modifier keys held, by code. */
  private held = new Set<string>()
  /** Keys pressed by position, by Mac code: what went down, to release the same. */
  private down = new Map<string, { keysym: number; code: string }>()

  constructor(private send: Send) {}

  key(keysym: number, code: string | null, down: boolean) {
    const mod = code ? MODIFIERS[code] : undefined
    if (code && mod) return this.modifier(code, mod, down)
    if (code === 'CapsLock' && this.layout) return // the Mac already applied it
    if (!this.layout) return this.send(keysym, null, down)
    if (!down) {
      const sent = code ? this.down.get(code) : undefined
      if (sent && code) {
        this.down.delete(code)
        this.send(sent.keysym, sent.code, false)
      }
      return
    }
    const target = isCharacter(keysym) ? this.layout.forKeysym(keysym) : undefined
    if (target && !this.holds('ctrl') && !this.holds('meta')) return this.typeKey(target, keysym)
    const pressed = target ? target.code : code
    if (!pressed) return
    if (code) this.down.set(code, { keysym, code: pressed })
    this.send(keysym, pressed, true)
    if (!code) this.send(keysym, pressed, false)
  }

  private holds(kind: string): boolean {
    return [...this.held].some((c) => MODIFIERS[c]?.kind === kind)
  }

  private modifier(code: string, mod: (typeof MODIFIERS)[string], down: boolean) {
    if (down === this.held.has(code)) return
    // Both Options are one Alt: it goes up when the last is released.
    const shared =
      mod.kind === 'alt' && [...this.held].some((c) => c !== code && MODIFIERS[c]?.kind === 'alt')
    if (down) this.held.add(code)
    else this.held.delete(code)
    if (!shared) this.send(mod.keysym, mod.code, down)
  }

  /** Types `target` with exactly its modifiers, then puts the held ones back. */
  private typeKey(target: LayoutKey, keysym: number) {
    const holdsShift = this.holds('shift')
    // The Mac used Option (and Shift, unless the guest needs it too) to make the character.
    const lift = new Map<string, (typeof MODIFIERS)[string]>()
    for (const c of this.held) {
      const m = MODIFIERS[c]
      if (m && (m.kind === 'alt' || (m.kind === 'shift' && !target.shift))) lift.set(m.code, m)
    }
    for (const m of lift.values()) this.send(m.keysym, m.code, false)
    tap({ ...target, shift: target.shift && !holdsShift }, keysym, this.send)
    for (const m of lift.values()) this.send(m.keysym, m.code, true)
  }
}

/** The keysym that types `char` (one code point) for QEMU's lookup, or `null` for none. */
export function keysymFor(char: string): number | null {
  const u = char.codePointAt(0)
  if (u === undefined) return null
  if (char === '\n') return XK_RETURN
  if (char === '\t') return XK_TAB
  if (u < 0x20 || (u >= 0x7f && u < 0xa0)) return null // control characters
  if (u <= 0xff) return u // Latin-1 keysyms are the code points
  return 0x01000000 | u // X11's Unicode keysyms
}

/** The most characters Type Clipboard types at once. */
export const MAX_TYPED = 10_000

/** What Type Clipboard did. */
export interface Typed {
  typed: number
  /** Characters the guest's layout has no key for (left out). */
  missing: number
}

/**
 * Types `text` with key presses, `delayMs` apart so slow guests (installers, firmware)
 * keep up. With the guest's `layout`, each character is its key with Shift or AltGr as
 * needed; without, a keysym for QEMU's lookup (unshifted keys only). Stops when `send`
 * returns false (the connection went away).
 */
export async function typeText(
  text: string,
  send: (keysym: number, code: string | null, down: boolean) => boolean,
  layout: GuestLayout | null,
  delayMs = 8,
): Promise<Typed> {
  const result: Typed = { typed: 0, missing: 0 }
  const chars = [...text.replace(/\r\n?/g, '\n')].slice(0, MAX_TYPED)
  for (const char of chars) {
    const keysym = keysymFor(char)
    if (keysym === null) continue
    let ok = true
    const sendOk: Send = (k, c, d) => {
      if (ok) ok = send(k, c, d)
    }
    if (layout) {
      const key = layout.forChar(char)
      if (!key) {
        result.missing++
        continue
      }
      tap(key, keysym, sendOk)
    } else {
      sendOk(keysym, null, true)
      sendOk(keysym, null, false)
    }
    if (!ok) break
    result.typed++
    if (delayMs > 0) await new Promise((r) => setTimeout(r, delayMs))
  }
  return result
}
