import { afterEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import LibraryEmptyState from '../components/shell/LibraryEmptyState.vue'
import VmListItem from '../components/sidebar/VmListItem.vue'

describe('LibraryEmptyState', () => {
  afterEach(() => vi.unstubAllGlobals())

  it('explains an old QEMU and copies the upgrade command', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined)
    vi.stubGlobal('navigator', { ...navigator, clipboard: { writeText } })
    const w = mount(LibraryEmptyState, {
      props: {
        kind: 'old-qemu',
        installHint: 'brew upgrade qemu',
        minVersion: '9.0',
        currentVersion: '8.2.1',
      },
    })
    expect(w.text()).toContain('QEMU needs an update')
    expect(w.text()).toContain('Your version is 8.2.1; upgrade it')
    expect(w.text()).toContain('QEMU 9.0 or later')
    await w.get('[data-test="copy-install"]').trigger('click')
    await flushPromises()
    expect(writeText).toHaveBeenCalledWith('brew upgrade qemu')
    expect(w.get('[data-test="copy-install"]').text()).toContain('Copied')
  })

  it('falls back to a generic command and hides the Homebrew step off macOS', () => {
    const w = mount(LibraryEmptyState, { props: { kind: 'no-qemu', hostOs: 'linux' } })
    expect(w.get('[data-test="install-command"]').text()).toBe(
      'Install QEMU with your package manager',
    )
    expect(w.text()).not.toContain('brew.sh')
  })

  it('emits create and recheck', async () => {
    const empty = mount(LibraryEmptyState, { props: { kind: 'no-vms' } })
    await empty.get('[data-test="create-first"]').trigger('click')
    expect(empty.emitted('create')).toHaveLength(1)
    const qemu = mount(LibraryEmptyState, { props: { kind: 'no-qemu', checking: true } })
    expect(qemu.get('[data-test="recheck"]').attributes('aria-busy')).toBe('true')
  })
})

describe('VmListItem states', () => {
  it.each([
    ['stopped', 'Stopped', 'm-status-dot--neutral'],
    ['starting', 'Starting…', 'm-status-dot--warning'],
    ['running', 'Running', 'm-status-dot--success'],
    ['paused', 'Paused', 'm-status-dot--warning'],
    ['stopping', 'Shutting down…', 'm-status-dot--warning'],
    ['crashed', 'Crashed', 'm-status-dot--danger'],
  ] as const)('%s shows "%s"', (state, label, dot) => {
    const w = mount(VmListItem, { props: { name: 'x', state } })
    expect(w.get('.vm-item__state').text()).toBe(label)
    expect(w.get('[data-test="dot"]').classes()).toContain(dot)
    expect(w.get('[data-test="dot"]').attributes('aria-label')).toBe(label)
  })
})
