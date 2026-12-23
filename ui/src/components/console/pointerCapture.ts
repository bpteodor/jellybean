// Mouse capture for the console: the host cursor is hidden and held, and its movement
// drives a virtual pointer over the guest screen. QEMU's pointer stays absolute (USB
// tablet), so noVNC gets ordinary mouse events at the virtual position.

export interface Point {
  x: number
  y: number
}

export interface Box {
  left: number
  top: number
  width: number
  height: number
}

/** The release shortcut: Control and Option pressed together (⌃⌥), nothing else. */
export function isReleaseCombo(e: KeyboardEvent): boolean {
  return (
    e.ctrlKey && e.altKey && !e.metaKey && !e.shiftKey && (e.key === 'Control' || e.key === 'Alt')
  )
}

/** Moves `pos` by (dx, dy), kept inside `box`. */
export function movePointer(pos: Point, dx: number, dy: number, box: Box): Point {
  const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v))
  return {
    x: clamp(pos.x + dx, box.left, box.left + Math.max(0, box.width - 1)),
    y: clamp(pos.y + dy, box.top, box.top + Math.max(0, box.height - 1)),
  }
}

/** Holds the host cursor ("grab") when Pointer Lock is not available. */
export type GrabFn = (on: boolean) => Promise<void>

const MOUSE_EVENTS = ['mousemove', 'mousedown', 'mouseup'] as const

/** Events this module re-sent to the canvas; they pass through untouched. */
const resent = new WeakSet<Event>()

function resend(target: HTMLElement, event: Event) {
  resent.add(event)
  target.dispatchEvent(event)
}

/**
 * Captures the mouse over `host`. Uses Pointer Lock where the web view offers it and the
 * window's cursor grab otherwise. Trusted mouse events over the screen are swallowed and
 * re-sent to the canvas at the virtual pointer position.
 */
export class PointerCapture {
  captured = false
  private pos: Point = { x: 0, y: 0 }
  private viaLock = false

  constructor(
    private host: HTMLElement,
    private canvas: () => HTMLElement | null,
    private onChange: (captured: boolean) => void,
    private grab: GrabFn,
  ) {}

  /** Starts capturing. */
  async start() {
    if (this.captured) return
    const canvas = this.canvas()
    if (!canvas) return
    const r = canvas.getBoundingClientRect()
    this.pos = { x: r.left + r.width / 2, y: r.top + r.height / 2 }
    this.captured = true
    for (const type of MOUSE_EVENTS) this.host.addEventListener(type, this.onMouse, true)
    this.host.addEventListener('wheel', this.onWheel, true)
    window.addEventListener('keydown', this.onKey, true)
    document.addEventListener('pointerlockchange', this.onLockChange)
    this.viaLock = false
    try {
      if (typeof this.host.requestPointerLock !== 'function') throw new Error('no pointer lock')
      await this.host.requestPointerLock()
      this.viaLock = document.pointerLockElement === this.host
    } catch {
      this.viaLock = false
    }
    if (!this.viaLock) await this.grab(true).catch(() => {})
    this.host.classList.add('vnc--captured')
    this.onChange(true)
  }

  /** Stops capturing and gives the cursor back. */
  async stop() {
    if (!this.captured) return
    this.captured = false
    for (const type of MOUSE_EVENTS) this.host.removeEventListener(type, this.onMouse, true)
    this.host.removeEventListener('wheel', this.onWheel, true)
    window.removeEventListener('keydown', this.onKey, true)
    document.removeEventListener('pointerlockchange', this.onLockChange)
    this.host.classList.remove('vnc--captured')
    if (this.viaLock && document.pointerLockElement === this.host) document.exitPointerLock()
    else if (!this.viaLock) await this.grab(false).catch(() => {})
    this.onChange(false)
  }

  /** The virtual pointer, in client coordinates. */
  get position(): Point {
    return { ...this.pos }
  }

  private onMouse = (e: MouseEvent) => {
    if (resent.has(e)) return // our own re-sent event: let noVNC have it
    const canvas = this.canvas()
    if (!canvas) return
    e.stopImmediatePropagation()
    e.preventDefault()
    const r = canvas.getBoundingClientRect()
    if (e.type === 'mousemove') {
      this.pos = movePointer(this.pos, e.movementX, e.movementY, r)
    }
    resend(
      canvas,
      new MouseEvent(e.type, {
        bubbles: true,
        cancelable: true,
        clientX: this.pos.x,
        clientY: this.pos.y,
        button: e.button,
        buttons: e.buttons,
      }),
    )
  }

  private onWheel = (e: WheelEvent) => {
    if (resent.has(e)) return
    const canvas = this.canvas()
    if (!canvas) return
    e.stopImmediatePropagation()
    e.preventDefault()
    resend(
      canvas,
      new WheelEvent('wheel', {
        bubbles: true,
        cancelable: true,
        clientX: this.pos.x,
        clientY: this.pos.y,
        deltaX: e.deltaX,
        deltaY: e.deltaY,
        deltaMode: e.deltaMode,
      }),
    )
  }

  private onKey = (e: KeyboardEvent) => {
    if (!isReleaseCombo(e)) return
    e.stopImmediatePropagation()
    e.preventDefault()
    void this.stop()
  }

  /** Esc (or the system) ended the pointer lock. */
  private onLockChange = () => {
    if (this.viaLock && document.pointerLockElement !== this.host) void this.stop()
  }
}
