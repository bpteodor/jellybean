import { describe, expect, it } from 'vitest'
import { deleteMessage, linkedClonesOf } from '../vmDelete'

const vm = (id: string, name: string) =>
  ({
    path: `/VMs/${name}.jellybean`,
    folder_name: name,
    error: null,
    last_used: null,
    config: { id, name },
  }) as never
const disk = (path: string, actual: number, backing: string | null = null) => ({
  drive_id: 'disk0',
  kind: 'disk' as const,
  path,
  error: null,
  info: {
    format: 'qcow2',
    virtual_size: 64 << 30,
    actual_size: actual,
    backing_file: backing,
    backing_format: null,
  },
})

describe('delete message', () => {
  const base = vm('a', 'Base')
  const clone = vm('b', 'Clone')
  const other = vm('c', 'Other')
  const drives = {
    a: [
      disk('/VMs/Base.jellybean/disks/disk0.qcow2', 3 * 1024 ** 3),
      {
        drive_id: 'cd0',
        kind: 'cdrom' as const,
        path: '/Users/me/alpine.iso',
        error: null,
        info: null,
      },
    ],
    b: [disk('/VMs/Clone.jellybean/disks/disk0.qcow2', 1, '/VMs/Base.jellybean/disks/disk0.qcow2')],
    c: [disk('/VMs/Other.jellybean/disks/disk0.qcow2', 1)],
  }

  it('finds the linked clones of a VM', () => {
    expect(linkedClonesOf(base, [base, clone, other], drives)).toEqual(['Clone'])
    expect(linkedClonesOf(clone, [base, clone, other], drives)).toEqual([])
  })

  it('says what goes to the Trash and what breaks', () => {
    expect(deleteMessage(base, [base, clone, other], drives)).toBe(
      'Its folder with its disk (3 GB on this Mac) goes to the Trash; you can put it back from there. ' +
        'ISOs elsewhere stay where they are. ' +
        'Linked clone “Clone” reads from its disks and will stop working.',
    )
    expect(deleteMessage(vm('x', 'Empty'), [], {})).toBe(
      'Its folder goes to the Trash; you can put it back from there.',
    )
  })
})
