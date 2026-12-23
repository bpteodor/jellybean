import { describe, expect, it } from 'vitest'
import { fstabLine, mountCaveat, mountCommand } from '../mount9p'

describe('9p mount instructions', () => {
  it('mounts by tag under /mnt, read-only when shared so', () => {
    expect(mountCommand('code', false)).toBe(
      'sudo mkdir -p /mnt/code && sudo mount -t 9p -o trans=virtio,version=9p2000.L,msize=524288 code /mnt/code',
    )
    expect(mountCommand('code', true)).toContain('msize=524288,ro code')
    expect(fstabLine('code', false)).toBe(
      'code /mnt/code 9p trans=virtio,version=9p2000.L,msize=524288,nofail 0 0',
    )
    expect(fstabLine('code', true)).toContain(',nofail,ro 0 0')
  })

  it('warns where the Linux commands do not apply', () => {
    expect(mountCaveat('linux')).toBeNull()
    expect(mountCaveat('windows')).toContain('no driver')
    expect(mountCaveat('other')).toContain('Linux')
  })
})
