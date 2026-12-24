import { describe, expect, it } from 'vitest'
import { keyFor, keysymFor, keysymsFor, typeText } from '../components/console/keyboard'

describe('keyboard', () => {
  it('keeps the code for physical keys and drops it for characters', () => {
    expect(keyFor('physical', 0x7a, 'KeyZ')).toEqual({ keysym: 0x7a, code: 'KeyZ' })
    expect(keyFor('characters', 0x7a, 'KeyZ')).toEqual({ keysym: 0x7a, code: null })
    expect(keyFor('characters', 0xffe9, 'MetaLeft')).toEqual({ keysym: 0xffeb, code: null })
    expect(keyFor('characters', 0xffe9, 'MetaRight')).toEqual({ keysym: 0xffec, code: null })
    expect(keyFor('physical', 0xffe9, 'MetaLeft')).toEqual({ keysym: 0xffe9, code: 'MetaLeft' })
  })

  it('maps characters to keysyms', () => {
    expect(keysymFor('a')).toBe(0x61)
    expect(keysymFor('@')).toBe(0x40)
    expect(keysymFor('ö')).toBe(0xf6)
    expect(keysymFor('€')).toBe(0x20ac)
    expect(keysymFor('ł')).toBe(0x1000142)
    expect(keysymFor('\n')).toBe(0xff0d)
    expect(keysymFor('\t')).toBe(0xff09)
    expect(keysymFor('\u0007')).toBeNull()
  })

  it('turns text into keysyms, one Return per line break', () => {
    expect(keysymsFor('a\r\nb\rc\n')).toEqual([0x61, 0xff0d, 0x62, 0xff0d, 0x63, 0xff0d])
    expect(keysymsFor('😀')).toEqual([0x1000000 | 0x1f600])
  })

  it('presses and releases each key, and stops when sending fails', async () => {
    const sent: [number, boolean][] = []
    expect(await typeText('ab', (k, down) => (sent.push([k, down]), true), 0)).toBe(2)
    expect(sent).toEqual([
      [0x61, true],
      [0x61, false],
      [0x62, true],
      [0x62, false],
    ])
    let calls = 0
    expect(await typeText('abc', () => ++calls < 3, 0)).toBe(1)
  })
})
