import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { isReleaseCombo, movePointer, PointerCapture } from '../components/console/pointerCapture'

const key = (init: KeyboardEventInit) => new KeyboardEvent('keydown', init)

function mouse(type: string, dx = 0, dy = 0, buttons = 0) {
  const e = new MouseEvent(type, {
    bubbles: true,
    cancelable: true,
    buttons,
    clientX: 1,
    clientY: 1,
  })
  Object.defineProperty(e, 'movementX', { value: dx })
  Object.defineProperty(e, 'movementY', { value: dy })
  return e
}

describe('pointer capture', () => {
  let host: HTMLElement
  let canvas: HTMLCanvasElement
  let seen: MouseEvent[]
  let grab: ReturnType<typeof vi.fn<(on: boolean) => Promise<void>>>
  let changes: boolean[]
  let cap: PointerCapture

  beforeEach(() => {
    document.body.innerHTML = ''
    host = document.createElement('div')
    canvas = document.createElement('canvas')
    host.appendChild(canvas)
    document.body.appendChild(host)
    canvas.getBoundingClientRect = () => ({ left: 10, top: 20, width: 100, height: 50 }) as DOMRect
    seen = []
    for (const t of ['mousemove', 'mousedown', 'mouseup', 'wheel'])
      canvas.addEventListener(t, (e) => seen.push(e as MouseEvent))
    grab = vi.fn<(on: boolean) => Promise<void>>().mockResolvedValue(undefined)
    changes = []
    cap = new PointerCapture(
      host,
      () => canvas,
      (on) => changes.push(on),
      grab,
    )
  })

  afterEach(async () => {
    await cap.stop()
  })

  it('knows the release shortcut', () => {
    expect(isReleaseCombo(key({ key: 'Alt', ctrlKey: true, altKey: true }))).toBe(true)
    expect(isReleaseCombo(key({ key: 'Control', ctrlKey: true, altKey: true }))).toBe(true)
    expect(isReleaseCombo(key({ key: 'Alt', altKey: true }))).toBe(false)
    expect(isReleaseCombo(key({ key: 'Delete', ctrlKey: true, altKey: true }))).toBe(false)
    expect(isReleaseCombo(key({ key: 'Alt', ctrlKey: true, altKey: true, metaKey: true }))).toBe(
      false,
    )
  })

  it('keeps the virtual pointer on the screen', () => {
    const box = { left: 10, top: 20, width: 100, height: 50 }
    expect(movePointer({ x: 50, y: 40 }, 5, -3, box)).toEqual({ x: 55, y: 37 })
    expect(movePointer({ x: 50, y: 40 }, -500, 500, box)).toEqual({ x: 10, y: 69 })
    expect(movePointer({ x: 50, y: 40 }, 500, -500, box)).toEqual({ x: 109, y: 20 })
  })

  it('passes events through untouched while not captured', () => {
    canvas.dispatchEvent(mouse('mousemove', 5, 5))
    expect(seen).toHaveLength(1)
    expect(seen[0].clientX).toBe(1)
  })

  it('drives a virtual pointer from mouse movement while captured', async () => {
    await cap.start()
    // No Pointer Lock in jsdom: the window grab is used instead.
    expect(grab).toHaveBeenCalledWith(true)
    expect(changes).toEqual([true])
    expect(host.classList.contains('vnc--captured')).toBe(true)
    expect(cap.position).toEqual({ x: 60, y: 45 })
    canvas.dispatchEvent(mouse('mousemove', 7, -5))
    canvas.dispatchEvent(mouse('mousedown', 0, 0, 1))
    expect(seen.map((e) => [e.type, e.clientX, e.clientY])).toEqual([
      ['mousemove', 67, 40],
      ['mousedown', 67, 40],
    ])
    expect(seen[1].buttons).toBe(1)
  })

  it('releases with ⌃⌥', async () => {
    await cap.start()
    window.dispatchEvent(key({ key: 'Alt', ctrlKey: true, altKey: true }))
    await Promise.resolve()
    await Promise.resolve()
    expect(cap.captured).toBe(false)
    expect(grab).toHaveBeenLastCalledWith(false)
    expect(changes).toEqual([true, false])
    expect(host.classList.contains('vnc--captured')).toBe(false)
    canvas.dispatchEvent(mouse('mousemove', 5, 5))
    expect(seen.at(-1)?.clientX).toBe(1)
  })
})
