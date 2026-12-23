import { describe, expect, it } from 'vitest'
import { fKey, KEY_COMBOS, pressCombo } from '../components/console/sendKeys'

describe('send keys', () => {
  it('presses in order and releases in reverse', () => {
    const sent: [number, string, boolean][] = []
    const combo = KEY_COMBOS.find((c) => c.id === 'ctrl-alt-del')!
    pressCombo(combo.keys, (k, c, d) => sent.push([k, c, d]))
    expect(sent).toEqual([
      [0xffe3, 'ControlLeft', true],
      [0xffe9, 'AltLeft', true],
      [0xffff, 'Delete', true],
      [0xffff, 'Delete', false],
      [0xffe9, 'AltLeft', false],
      [0xffe3, 'ControlLeft', false],
    ])
  })

  it('has the console-switching combos with the right F keys', () => {
    expect(fKey(1)).toEqual({ keysym: 0xffbe, code: 'F1' })
    expect(fKey(12)).toEqual({ keysym: 0xffc9, code: 'F12' })
    const f2 = KEY_COMBOS.find((c) => c.id === 'ctrl-alt-f2')!
    expect(f2.label).toBe('Ctrl+Alt+F2')
    expect(f2.keys.at(-1)).toEqual({ keysym: 0xffbf, code: 'F2' })
    expect(new Set(KEY_COMBOS.map((c) => c.id)).size).toBe(KEY_COMBOS.length)
  })
})
