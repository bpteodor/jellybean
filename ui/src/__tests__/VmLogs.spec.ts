import { beforeEach, describe, expect, it, vi } from 'vitest'
import { a11yViolations } from './a11y'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'

const commands = vi.hoisted(() => ({
  vmLogs: vi.fn(),
  readVmLog: vi.fn(),
  vmDiagnostics: vi.fn(),
  openVmLog: vi.fn(),
}))
vi.mock('../bindings', () => ({ commands, events: {} }))
const copied = vi.hoisted(() => vi.fn())
vi.mock('../format', async (orig) => ({
  ...(await orig<typeof import('../format')>()),
  copyText: copied,
}))

import VmLogs from '../components/detail/VmLogs.vue'
import { classifyLine, logLines, MAX_LINES } from '../components/detail/logView'
import { useToastsStore } from '../stores/toasts'

const LOG = [
  '# Started by Jellybean 0.1.0',
  '# Accelerator: hvf',
  'qemu-system-aarch64: warning: host doesn’t support requested feature',
  "qemu-system-aarch64: -drive file=x: Could not open 'x': No such file",
  'all fine',
  '',
].join('\n')

describe('logView', () => {
  it('classifies lines', () => {
    expect(classifyLine('# Started by Jellybean')).toBe('meta')
    expect(classifyLine('qemu: warning: the error was ignored')).toBe('warning')
    expect(classifyLine("qemu: Could not open 'x'")).toBe('error')
    expect(classifyLine('qemu-system-x86_64: terminating on signal 15 from pid 1')).toBe('error')
    expect(classifyLine('VNC server running on 127.0.0.1:5900')).toBe('plain')
  })

  it('numbers lines, filters problems and keeps the end of long logs', () => {
    const lines = logLines(LOG)
    expect(lines.map((l) => l.n)).toEqual([1, 2, 3, 4, 5])
    expect(logLines(LOG, true).map((l) => l.n)).toEqual([3, 4])
    const long = Array.from({ length: MAX_LINES + 10 }, (_, i) => `l${i}`).join('\n')
    const kept = logLines(long)
    expect(kept).toHaveLength(MAX_LINES)
    expect(kept[0]?.n).toBe(11)
  })
})

describe('VmLogs', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    commands.vmLogs.mockResolvedValue([
      { name: 'qemu-20261223-174437.log', started: '2026-12-23T17:44:37Z', size: 100 },
      { name: 'qemu-20261222-090000.log', started: '2026-12-22T09:00:00Z', size: 50 },
    ])
    commands.readVmLog.mockImplementation((_id: string, name: string) =>
      Promise.resolve({
        text: name.includes('1222') ? '# old\nbooted\n' : LOG,
        truncated: false,
      }),
    )
  })

  it('shows the newest log with problems marked, and older ones on request', async () => {
    const w = mount(VmLogs, { props: { vmId: 'a', state: 'stopped' } })
    await flushPromises()
    expect(commands.readVmLog).toHaveBeenCalledWith('a', 'qemu-20261223-174437.log')
    expect(w.findAll('.vm-logs__line')).toHaveLength(5)
    expect(w.findAll('.vm-logs__line--warning')).toHaveLength(1)
    expect(w.findAll('.vm-logs__line--error')).toHaveLength(1)
    expect(w.get('[data-test="log-counts"]').text()).toMatch(/1 error\s*1 warning/)
    expect(w.get('select').text()).toContain('(newest)')

    await w.get('[data-test="log-problems"] [role="switch"]').trigger('click')
    expect(w.findAll('.vm-logs__line')).toHaveLength(2)
    await w.get('[data-test="log-problems"] [role="switch"]').trigger('click')

    await w.get('select').setValue('1')
    await flushPromises()
    expect(commands.readVmLog).toHaveBeenLastCalledWith('a', 'qemu-20261222-090000.log')
    expect(w.get('[data-test="log-text"]').text()).toContain('booted')
    // A reload keeps the older log chosen.
    await w.get('[data-test="log-reload"]').trigger('click')
    await flushPromises()
    expect(commands.readVmLog).toHaveBeenLastCalledWith('a', 'qemu-20261222-090000.log')
  })

  it('has no axe violations', async () => {
    const w = mount(VmLogs, { props: { vmId: 'a', state: 'stopped' }, attachTo: document.body })
    await flushPromises()
    expect(await a11yViolations(w.element)).toEqual([])
    w.unmount()
  })

  it('says when there are no logs, and copies diagnostics', async () => {
    commands.vmLogs.mockResolvedValue([])
    commands.vmDiagnostics.mockResolvedValue('Jellybean diagnostics\n…')
    const w = mount(VmLogs, { props: { vmId: 'a', state: 'stopped' } })
    await flushPromises()
    expect(w.get('[data-test="log-empty"]').text()).toContain('No logs yet')
    await w.get('[data-test="copy-diagnostics"]').trigger('click')
    await flushPromises()
    expect(commands.vmDiagnostics).toHaveBeenCalledWith('a')
    expect(copied).toHaveBeenCalledWith('Jellybean diagnostics\n…')
    expect(useToastsStore().items.at(-1)?.title).toBe('Diagnostics copied')
  })

  it('reloads when the VM starts (a new log)', async () => {
    const w = mount(VmLogs, { props: { vmId: 'a', state: 'stopped' } })
    await flushPromises()
    commands.vmLogs.mockClear()
    await w.setProps({ state: 'starting' })
    expect(commands.vmLogs).not.toHaveBeenCalled()
    await w.setProps({ state: 'running' })
    await flushPromises()
    expect(commands.vmLogs).toHaveBeenCalledTimes(1)
  })
})
