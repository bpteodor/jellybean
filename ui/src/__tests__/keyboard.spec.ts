import { describe, expect, it } from 'vitest'
import type { KeymapEntry_Serialize } from '../bindings'
import { CharacterInput, GuestLayout, keysymFor, typeText } from '../components/console/keyboard'

// A slice of QEMU's German keymap.
const entry = (
  keysym: number,
  char: number | null,
  code: string,
  mods = '',
): KeymapEntry_Serialize => ({
  keysym,
  char,
  code,
  shift: mods.includes('shift'),
  altgr: mods.includes('altgr'),
})
const DE = new GuestLayout([
  entry(0x71, 0x71, 'KeyQ'), // q
  entry(0x51, 0x51, 'KeyQ', 'shift'), // Q
  entry(0x40, 0x40, 'KeyQ', 'altgr'), // @
  entry(0x7a, 0x7a, 'KeyY'), // z
  entry(0x5a, 0x5a, 'KeyY', 'shift'), // Z
  entry(0x32, 0x32, 'Digit2'), // 2
  entry(0x22, 0x22, 'Digit2', 'shift'), // "
  entry(0x31, 0x31, 'Digit1'), // 1
  entry(0x21, 0x21, 'Digit1', 'shift'), // !
  entry(0x1b3, 0x142, 'KeyL', 'altgr'), // ł
  entry(0xff0d, 0x0d, 'Enter'),
  entry(0xff09, 0x09, 'Tab'),
  entry(0xffea, null, 'AltRight'),
])

type Event = [number, string | null, boolean]
function recorder() {
  const sent: Event[] = []
  return { sent, send: (k: number, c: string | null, d: boolean) => void sent.push([k, c, d]) }
}
const SHIFT_DOWN: Event = [0xffe1, 'ShiftLeft', true]
const SHIFT_UP: Event = [0xffe1, 'ShiftLeft', false]
const ALTGR_DOWN: Event = [0xfe03, 'AltRight', true]
const ALTGR_UP: Event = [0xfe03, 'AltRight', false]
const ALT_DOWN: Event = [0xffe9, 'AltLeft', true]
const ALT_UP: Event = [0xffe9, 'AltLeft', false]

describe('GuestLayout', () => {
  it('finds the key with the fewest modifiers for a keysym or a character', () => {
    expect(DE.forKeysym(0x40)).toEqual({ code: 'KeyQ', shift: false, altgr: true })
    expect(DE.forKeysym(0x51)).toEqual({ code: 'KeyQ', shift: true, altgr: false })
    expect(DE.forChar('ł')).toEqual({ code: 'KeyL', shift: false, altgr: true })
    expect(DE.forKeysym(0x1000142)).toEqual(DE.forChar('ł')) // Unicode keysym
    expect(DE.forChar('\n')?.code).toBe('Enter')
    expect(DE.forChar('€')).toBeUndefined()
  })
})

describe('typeText', () => {
  it('presses Shift and AltGr as each character needs on the guest layout', async () => {
    const { sent, send } = recorder()
    const ok = (k: number, c: string | null, d: boolean) => (send(k, c, d), true)
    expect(await typeText('Q@ł\n', ok, DE, 0)).toEqual({ typed: 4, missing: 0 })
    expect(sent).toEqual([
      SHIFT_DOWN,
      [0x51, 'KeyQ', true],
      [0x51, 'KeyQ', false],
      SHIFT_UP,
      ALTGR_DOWN,
      [0x40, 'KeyQ', true],
      [0x40, 'KeyQ', false],
      ALTGR_UP,
      ALTGR_DOWN,
      [0x1000142, 'KeyL', true],
      [0x1000142, 'KeyL', false],
      ALTGR_UP,
      [0xff0d, 'Enter', true],
      [0xff0d, 'Enter', false],
    ])
  })

  it('leaves out characters the layout lacks, and stops when sending fails', async () => {
    expect(await typeText('q€q', () => true, DE, 0)).toEqual({ typed: 2, missing: 1 })
    let calls = 0
    expect(await typeText('qqq', () => ++calls < 3, DE, 0)).toEqual({ typed: 1, missing: 0 })
  })

  it('sends keysyms for QEMU without a layout', async () => {
    const { sent, send } = recorder()
    await typeText('a\r\n', (k, c, d) => (send(k, c, d), true), null, 0)
    expect(sent).toEqual([
      [0x61, null, true],
      [0x61, null, false],
      [0xff0d, null, true],
      [0xff0d, null, false],
    ])
  })

  it('maps characters to keysyms', () => {
    expect(keysymFor('a')).toBe(0x61)
    expect(keysymFor('ö')).toBe(0xf6)
    expect(keysymFor('ł')).toBe(0x1000142)
    expect(keysymFor('\t')).toBe(0xff09)
    expect(keysymFor('\u0007')).toBeNull()
  })
})

describe('CharacterInput', () => {
  function input() {
    const r = recorder()
    const chars = new CharacterInput(r.send)
    chars.layout = DE
    return { ...r, chars }
  }

  it('types a character the Mac made with Shift using the guest’s modifiers', () => {
    // US Mac: Shift+2 is @; on the German guest @ is AltGr+Q.
    const { sent, chars } = input()
    chars.key(0xffe1, 'ShiftLeft', true)
    chars.key(0x40, 'Digit2', true)
    chars.key(0x40, 'Digit2', false)
    chars.key(0xffe1, 'ShiftLeft', false)
    expect(sent).toEqual([
      SHIFT_DOWN,
      SHIFT_UP,
      ALTGR_DOWN,
      [0x40, 'KeyQ', true],
      [0x40, 'KeyQ', false],
      ALTGR_UP,
      SHIFT_DOWN,
      SHIFT_UP,
    ])
  })

  it('keeps Shift held when the guest needs it too', () => {
    const { sent, chars } = input()
    chars.key(0xffe1, 'ShiftLeft', true)
    chars.key(0x5a, 'KeyZ', true) // Z: Shift+Y on the guest
    expect(sent).toEqual([SHIFT_DOWN, [0x5a, 'KeyY', true], [0x5a, 'KeyY', false]])
  })

  it('makes Option Alt for keys that are not characters', () => {
    // noVNC turns Option into Mode_switch / ISO_Level3_Shift on a Mac.
    const { sent, chars } = input()
    chars.key(0xff7e, 'AltLeft', true)
    chars.key(0xff09, 'Tab', true)
    chars.key(0xff09, 'Tab', false)
    chars.key(0xff7e, 'AltLeft', false)
    expect(sent).toEqual([ALT_DOWN, [0xff09, 'Tab', true], [0xff09, 'Tab', false], ALT_UP])
  })

  it('lifts Alt for a character Option made, and both Options are one Alt', () => {
    const { sent, chars } = input()
    chars.key(0xfe03, 'AltRight', true)
    chars.key(0xff7e, 'AltLeft', true)
    chars.key(0x40, 'KeyL', true) // German Mac: Option+L is @
    chars.key(0xff7e, 'AltLeft', false)
    chars.key(0xfe03, 'AltRight', false)
    expect(sent).toEqual([
      ALT_DOWN,
      ALT_UP,
      ALTGR_DOWN,
      [0x40, 'KeyQ', true],
      [0x40, 'KeyQ', false],
      ALTGR_UP,
      ALT_DOWN,
      ALT_UP,
    ])
  })

  it('sends a character the guest lacks by position, with Alt held (Alt+F)', () => {
    const { sent, chars } = input()
    chars.key(0xff7e, 'AltLeft', true)
    chars.key(0x8f6, 'KeyF', true) // ƒ
    chars.key(0x8f6, 'KeyF', false)
    expect(sent).toEqual([ALT_DOWN, [0x8f6, 'KeyF', true], [0x8f6, 'KeyF', false]])
  })

  it('sends shortcuts as the guest’s key for the letter, ⌘ as Super', () => {
    const { sent, chars } = input()
    chars.key(0xffe3, 'ControlLeft', true)
    chars.key(0x7a, 'KeyZ', true)
    chars.key(0x7a, 'KeyZ', false)
    chars.key(0xffe3, 'ControlLeft', false)
    chars.key(0xffe9, 'MetaLeft', true)
    expect(sent).toEqual([
      [0xffe3, 'ControlLeft', true],
      [0x7a, 'KeyY', true],
      [0x7a, 'KeyY', false],
      [0xffe3, 'ControlLeft', false],
      [0xffeb, 'MetaLeft', true],
    ])
  })

  it('sends keysyms only without a layout', () => {
    const { sent, chars } = input()
    chars.layout = null
    chars.key(0x40, 'Digit2', true)
    expect(sent).toEqual([[0x40, null, true]])
  })
})
