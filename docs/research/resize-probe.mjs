// M5.4.2 research probe (see resize.md). Connects like noVNC, asks for ExtendedDesktopSize, sends SetDesktopSize(w, h) and prints
// what the server answers. Usage: node resize.mjs <wsport> <password> <w> <h>
import { DESECBCipher } from '../../node_modules/@novnc/novnc/core/crypto/des.js'
const [port, password, W, H] = process.argv.slice(2)
const ws = new WebSocket(`ws://127.0.0.1:${port}`, ['binary'])
ws.binaryType = 'arraybuffer'
let buf = new Uint8Array(0)
let step = 0,
  bpp = 4,
  fbw = 0,
  fbh = 0,
  rects = 0,
  sentResize = false,
  updates = 0
const need = (n) => buf.length >= n
const take = (n) => {
  const r = buf.slice(0, n)
  buf = buf.slice(n)
  return r
}
const u16 = (b, o) => (b[o] << 8) | b[o + 1]
const u32 = (b, o) => ((b[o] << 24) >>> 0) + ((b[o + 1] << 16) | (b[o + 2] << 8) | b[o + 3])
const s32 = (b, o) => (b[o] << 24) | (b[o + 1] << 16) | (b[o + 2] << 8) | b[o + 3]
function send(arr) {
  ws.send(new Uint8Array(arr))
}
function fbRequest(incr) {
  send([3, incr, 0, 0, 0, 0, fbw >> 8, fbw & 255, fbh >> 8, fbh & 255])
}
let rect = null
ws.onmessage = (e) => {
  const b = new Uint8Array(e.data)
  const nb = new Uint8Array(buf.length + b.length)
  nb.set(buf)
  nb.set(b, buf.length)
  buf = nb
  for (;;) {
    if (step === 0) {
      if (!need(12)) return
      take(12)
      ws.send(new TextEncoder().encode('RFB 003.008\n'))
      step = 1
    } else if (step === 1) {
      if (!need(1) || !need(1 + buf[0])) return
      take(1 + buf[0])
      send([2])
      step = 2
    } else if (step === 2) {
      if (!need(16)) return
      const c = DESECBCipher.importKey(password.split('').map((x) => x.charCodeAt(0)))
      ws.send(c.encrypt({}, take(16)))
      step = 3
    } else if (step === 3) {
      if (!need(4)) return
      const r = take(4)
      if (u32(r, 0) !== 0) {
        console.log('auth failed')
        process.exit(1)
      }
      send([1])
      step = 4
    } else if (step === 4) {
      if (!need(24)) return
      const h = buf.slice(0, 24)
      const nl = u32(h, 20)
      if (!need(24 + nl)) return
      take(24 + nl)
      fbw = u16(h, 0)
      fbh = u16(h, 2)
      bpp = h[4] / 8
      console.log(`initial framebuffer ${fbw}x${fbh}`)
      // SetEncodings: raw(0), DesktopSize(-223), ExtendedDesktopSize(-308)
      const encs = [0, -223, -308]
      const m = [2, 0, 0, encs.length]
      for (const x of encs) m.push((x >>> 24) & 255, (x >>> 16) & 255, (x >>> 8) & 255, x & 255)
      send(m)
      fbRequest(0)
      step = 5
    } else if (step === 5) {
      // message header
      if (!need(1)) return
      const t = buf[0]
      if (t === 0) {
        if (!need(4)) return
        const h = take(4)
        rects = u16(h, 2)
        updates++
        step = 6
      } else if (t === 2) {
        take(1)
      } // bell
      else if (t === 3) {
        if (!need(8)) return
        const l = u32(buf, 4)
        if (!need(8 + l)) return
        take(8 + l)
      } else {
        console.log('unknown msg', t)
        process.exit(3)
      }
    } else if (step === 6) {
      // rect header
      if (rects === 0) {
        if (!sentResize && updates >= 1) {
          sentResize = true
          const w = +W,
            h = +H
          console.log(`sending SetDesktopSize ${w}x${h}`)
          send([
            251,
            0,
            w >> 8,
            w & 255,
            h >> 8,
            h & 255,
            1,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            w >> 8,
            w & 255,
            h >> 8,
            h & 255,
            0,
            0,
            0,
            0,
          ])
          setTimeout(() => fbRequest(1), 300)
          setTimeout(() => {
            console.log(`final framebuffer ${fbw}x${fbh}`)
            process.exit(0)
          }, 8000)
        } else setTimeout(() => fbRequest(1), 200)
        step = 5
        continue
      }
      if (!need(12)) return
      rect = { x: u16(buf, 0), y: u16(buf, 2), w: u16(buf, 4), h: u16(buf, 6), enc: s32(buf, 8) }
      take(12)
      rects--
      if (rect.enc === 0) step = 7
      else if (rect.enc === -223) {
        fbw = rect.w
        fbh = rect.h
        console.log(`DesktopSize -> ${fbw}x${fbh}`)
        fbRequest(0)
      } else if (rect.enc === -308) step = 8
      else {
        console.log('unexpected encoding', rect.enc)
        process.exit(3)
      }
    } else if (step === 7) {
      const n = rect.w * rect.h * bpp
      if (!need(n)) return
      take(n)
      step = 6
    } else if (step === 8) {
      if (!need(4)) return
      const ns = buf[0]
      if (!need(4 + 16 * ns)) return
      take(4 + 16 * ns)
      const changed = fbw !== rect.w || fbh !== rect.h
      fbw = rect.w
      fbh = rect.h
      const who = rect.x === 0 ? 'server' : rect.x === 1 ? 'reply to us' : 'other client'
      const status = ['ok', 'prohibited', 'out of resources', 'invalid'][rect.y] ?? rect.y
      if (changed || rect.x !== 0)
        console.log(`ExtendedDesktopSize ${rect.w}x${rect.h} (${who}, status ${status})`)
      if (rect.x === 0 && changed && updates > 1) fbRequest(0)
      step = 6
    }
  }
}
ws.onerror = (e) => {
  console.log('ws error', e.message)
  process.exit(2)
}
