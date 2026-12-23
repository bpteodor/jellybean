// Key combinations the host would catch (⌘Tab, Ctrl+Alt+F1 on a Mac switches spaces…),
// sent to the guest from a menu instead.

/** One key: its X11 keysym and the browser `code` (noVNC turns that into a scancode). */
export interface Key {
  keysym: number
  code: string
}

export interface KeyCombo {
  id: string
  label: string
  keys: Key[]
}

const K = {
  ctrl: { keysym: 0xffe3, code: 'ControlLeft' },
  alt: { keysym: 0xffe9, code: 'AltLeft' },
  shift: { keysym: 0xffe1, code: 'ShiftLeft' },
  super: { keysym: 0xffeb, code: 'MetaLeft' },
  del: { keysym: 0xffff, code: 'Delete' },
  backspace: { keysym: 0xff08, code: 'Backspace' },
  tab: { keysym: 0xff09, code: 'Tab' },
  esc: { keysym: 0xff1b, code: 'Escape' },
  print: { keysym: 0xff61, code: 'PrintScreen' },
} satisfies Record<string, Key>

/** F1…F12. */
export function fKey(n: number): Key {
  return { keysym: 0xffbe + n - 1, code: `F${n}` }
}

export const KEY_COMBOS: KeyCombo[] = [
  { id: 'ctrl-alt-del', label: 'Ctrl+Alt+Del', keys: [K.ctrl, K.alt, K.del] },
  { id: 'ctrl-alt-backspace', label: 'Ctrl+Alt+Backspace', keys: [K.ctrl, K.alt, K.backspace] },
  ...[1, 2, 3, 4, 5, 6, 7].map((n) => ({
    id: `ctrl-alt-f${n}`,
    label: `Ctrl+Alt+F${n}`,
    keys: [K.ctrl, K.alt, fKey(n)],
  })),
  { id: 'alt-tab', label: 'Alt+Tab', keys: [K.alt, K.tab] },
  { id: 'alt-f4', label: 'Alt+F4', keys: [K.alt, fKey(4)] },
  { id: 'ctrl-esc', label: 'Ctrl+Esc', keys: [K.ctrl, K.esc] },
  { id: 'super', label: 'Windows / Super key', keys: [K.super] },
  { id: 'print', label: 'Print Screen', keys: [K.print] },
]

/** Presses `keys` in order and releases them in reverse, through `send`. */
export function pressCombo(
  keys: Key[],
  send: (keysym: number, code: string, down: boolean) => void,
) {
  for (const k of keys) send(k.keysym, k.code, true)
  for (const k of [...keys].reverse()) send(k.keysym, k.code, false)
}
