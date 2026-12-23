import { beforeEach, describe, expect, it, vi } from 'vitest'
import { a11yViolations } from './a11y'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'

const commands = vi.hoisted(() => ({
  snapshotEligibility: vi.fn(),
  listSnapshots: vi.fn(),
  takeSnapshot: vi.fn(),
  restoreSnapshot: vi.fn(),
  deleteSnapshot: vi.fn(),
}))
vi.mock('../bindings', () => ({ commands, events: {} }))

import VmSnapshots from '../components/detail/VmSnapshots.vue'
import {
  defaultSnapshotName,
  restoreBlocked,
  snapshotContents,
  snapshotNameError,
} from '../components/detail/snapshots'
import { useToastsStore } from '../stores/toasts'
import type { RunState } from '../stores/vms'

const ALLOWED = { allowed: true, reasons: [], warnings: [], drives: ['disk0'], vmstate: 'disk0' }
const snap = (name: string, date: number, state: number, complete = true) => ({
  name,
  date_sec: date,
  vm_state_size: state,
  has_state: state > 0,
  complete,
})

function mountList(state: RunState = 'running') {
  return mount(VmSnapshots, {
    props: { vmId: 'a', vmName: 'Alpine', state },
    attachTo: document.body,
  })
}
const q = (sel: string) => document.querySelector(sel) as HTMLElement
/** The last button with this label (the dialog's, which opens after the list). */
const button = (label: string) =>
  [...document.querySelectorAll('button')].filter((b) => b.textContent?.trim() === label).at(-1)!

describe('snapshot helpers', () => {
  it('names, contents and restore rules', () => {
    expect(defaultSnapshotName(new Date(2026, 11, 23, 9, 5))).toBe('Snapshot 2026-12-23 09.05')
    expect(snapshotNameError('  ', [])).toContain('name')
    expect(snapshotNameError('42', [])).toContain('digits')
    expect(snapshotNameError('x'.repeat(65), [])).toContain('64')
    expect(snapshotNameError('a\tb', [])).toContain('Control')
    expect(snapshotNameError('clean ', ['clean'])).toContain('exists')
    expect(snapshotNameError('v2', [])).toBe('')
    expect(snapshotContents(snap('a', 1, 0))).toBe('Disks only')
    expect(snapshotContents(snap('a', 1, 512 * 1024 * 1024))).toBe('Disks + 512 MB memory')
    expect(restoreBlocked(snap('a', 1, 0), true)).toContain('shut the VM down')
    expect(restoreBlocked(snap('a', 1, 0), false)).toBe('')
    expect(restoreBlocked(snap('a', 1, 9, false), false)).toContain('disk was added')
  })
})

describe('VmSnapshots', () => {
  beforeEach(() => {
    document.body.innerHTML = ''
    setActivePinia(createPinia())
    Object.values(commands).forEach((c) => c.mockReset())
    commands.snapshotEligibility.mockResolvedValue(ALLOWED)
    commands.listSnapshots.mockResolvedValue([])
    commands.takeSnapshot.mockResolvedValue(null)
    commands.restoreSnapshot.mockResolvedValue(null)
    commands.deleteSnapshot.mockResolvedValue(null)
  })

  it('explains why snapshots are off', async () => {
    commands.snapshotEligibility.mockResolvedValue({
      ...ALLOWED,
      allowed: false,
      reasons: ['Disk "disk1" (big.img) is a raw image.'],
    })
    const w = mountList()
    await flushPromises()
    expect(q('[data-test="snapshot-reasons"]').textContent).toContain('big.img')
    expect(w.find('[data-test="snapshot-take"]').attributes('disabled')).toBeDefined()
    expect(commands.listSnapshots).not.toHaveBeenCalled()
    w.unmount()
  })

  it('lists newest first with date and contents, and shows warnings', async () => {
    commands.snapshotEligibility.mockResolvedValue({ ...ALLOWED, warnings: ['Shared folders…'] })
    commands.listSnapshots.mockResolvedValue([snap('cold', 100, 0), snap('live', 200, 1 << 30)])
    const w = mountList()
    await flushPromises()
    const names = [...document.querySelectorAll('.snapshots__name')].map((n) => n.textContent)
    expect(names).toEqual(['live', 'cold'])
    expect(q('[data-test="snapshot-live"]').textContent).toContain('Disks + 1 GB memory')
    expect(q('[data-test="snapshot-warning"]').textContent).toContain('Shared folders')
    // Running: the disk-only snapshot can't be restored now.
    expect(q('[data-test="snapshot-restore-cold"]').hasAttribute('disabled')).toBe(true)
    expect(q('[data-test="snapshot-restore-live"]').hasAttribute('disabled')).toBe(false)
    w.unmount()
  })

  it('has no axe violations in the list and the Take dialog', async () => {
    commands.snapshotEligibility.mockResolvedValue({ ...ALLOWED, warnings: ['Shared folders…'] })
    commands.listSnapshots.mockResolvedValue([snap('cold', 100, 0), snap('live', 200, 1 << 30)])
    const w = mountList()
    await flushPromises()
    const found = await a11yViolations()
    q('[data-test="snapshot-take"]').click()
    await flushPromises()
    found.push(...(await a11yViolations()).map((v) => `take: ${v}`))
    expect(found).toEqual([])
    w.unmount()
  })

  it('takes a named snapshot and reloads', async () => {
    const w = mountList()
    await flushPromises()
    expect(q('[data-test="snapshot-empty"]').textContent).toContain('disks and memory')
    q('[data-test="snapshot-take"]').click()
    await flushPromises()
    const input = q('[data-test="snapshot-name"] input') as HTMLInputElement
    expect(input.value).toMatch(/^Snapshot \d{4}-\d\d-\d\d \d\d\.\d\d$/)
    input.value = '42'
    input.dispatchEvent(new Event('input'))
    await flushPromises()
    expect(q('[data-test="snapshot-take-confirm"]').hasAttribute('disabled')).toBe(true)
    input.value = ' before update '
    input.dispatchEvent(new Event('input'))
    await flushPromises()
    commands.listSnapshots.mockResolvedValue([snap('before update', 300, 1)])
    q('[data-test="snapshot-take-confirm"]').click()
    await flushPromises()
    expect(commands.takeSnapshot).toHaveBeenCalledWith('a', 'before update')
    expect(document.querySelector('[data-test="snapshot-before update"]')).not.toBeNull()
    expect(useToastsStore().items.at(-1)?.title).toBe('Snapshot “before update” taken')
    w.unmount()
  })

  it('restores and deletes after confirming; failures show a toast', async () => {
    commands.listSnapshots.mockResolvedValue([snap('cold', 100, 0)])
    const w = mountList('stopped')
    await flushPromises()
    q('[data-test="snapshot-restore-cold"]').click()
    await flushPromises()
    expect(document.body.textContent).toContain('The disks go back to this moment.')
    button('Restore').click()
    await flushPromises()
    expect(commands.restoreSnapshot).toHaveBeenCalledWith('a', 'cold')

    commands.deleteSnapshot.mockRejectedValueOnce({ kind: 'Busy', message: 'QEMU is busy.' })
    q('[data-test="snapshot-delete-cold"]').click()
    await flushPromises()
    button('Delete').click()
    await flushPromises()
    expect(commands.deleteSnapshot).toHaveBeenCalledWith('a', 'cold')
    expect(useToastsStore().items.at(-1)?.message).toBe('QEMU is busy.')
    w.unmount()
  })

  it('reloads when the VM starts or stops', async () => {
    const w = mountList('stopped')
    await flushPromises()
    expect(commands.listSnapshots).toHaveBeenCalledTimes(1)
    await w.setProps({ state: 'starting' })
    await w.setProps({ state: 'running' })
    await flushPromises()
    expect(commands.listSnapshots).toHaveBeenCalledTimes(2)
    // A pause and resume (e.g. while QEMU saves a snapshot) changes nothing.
    await w.setProps({ state: 'paused' })
    await w.setProps({ state: 'running' })
    await flushPromises()
    expect(commands.listSnapshots).toHaveBeenCalledTimes(2)
    w.unmount()
  })
})
