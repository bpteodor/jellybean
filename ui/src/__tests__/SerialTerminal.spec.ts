import { beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'

type Out = { payload: { id: string; data: string; closed: boolean } }
const h = vi.hoisted(() => ({
  out: null as null | ((e: Out) => void),
  onData: null as null | ((d: string) => void),
  written: [] as string[],
  disposed: false,
  unlisten: vi.fn(),
}))
vi.mock('@xterm/xterm', () => ({
  Terminal: class {
    loadAddon() {}
    open() {}
    focus() {}
    write(d: string) {
      h.written.push(d)
    }
    onData(cb: (d: string) => void) {
      h.onData = cb
    }
    dispose() {
      h.disposed = true
    }
  },
}))
vi.mock('@xterm/addon-fit', () => ({
  FitAddon: class {
    fit() {}
  },
}))
const commands = vi.hoisted(() => ({
  terminalAttach: vi.fn(),
  terminalSend: vi.fn().mockResolvedValue(null),
  terminalDetach: vi.fn().mockResolvedValue(null),
}))
vi.mock('../bindings', () => ({
  commands,
  events: {
    vmTerminal: {
      listen: vi.fn(async (cb: (e: Out) => void) => {
        h.out = cb
        return h.unlisten
      }),
    },
  },
}))

import SerialTerminal from '../components/console/SerialTerminal.vue'

describe('SerialTerminal', () => {
  beforeEach(() => {
    h.written = []
    h.disposed = false
    h.unlisten.mockClear()
    Object.values(commands).forEach((c) => c.mockClear())
    commands.terminalAttach.mockResolvedValue(null)
  })

  it('attaches, shows output, sends typing, detaches on unmount', async () => {
    const w = mount(SerialTerminal, { props: { vmId: 'a' } })
    await flushPromises()
    expect(commands.terminalAttach).toHaveBeenCalledWith('a')
    h.out!({ payload: { id: 'a', data: 'login: ', closed: false } })
    h.out!({ payload: { id: 'other', data: 'nope', closed: false } })
    expect(h.written).toEqual(['login: '])
    h.onData!('root\r')
    expect(commands.terminalSend).toHaveBeenCalledWith('a', 'root\r')
    h.out!({ payload: { id: 'a', data: '', closed: true } })
    await flushPromises()
    expect(w.find('[data-test="terminal-error"]').text()).toContain('closed')
    w.unmount()
    expect(commands.terminalDetach).toHaveBeenCalledWith('a')
    expect(h.unlisten).toHaveBeenCalled()
    expect(h.disposed).toBe(true)
  })

  it('says why it could not attach', async () => {
    commands.terminalAttach.mockRejectedValue({
      kind: 'NotFound',
      message: "The VM's serial port is not available. Start the VM first.",
    })
    const w = mount(SerialTerminal, { props: { vmId: 'a' } })
    await flushPromises()
    expect(w.find('[data-test="terminal-error"]').text()).toContain('Start the VM first')
    w.unmount()
  })
})
