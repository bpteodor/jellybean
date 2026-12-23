import { describe, expect, it } from 'vitest'
import { formatCommand, shellQuote } from '../shellQuote'

describe('shellQuote', () => {
  it('leaves plain words and quotes the rest', () => {
    expect(shellQuote('-machine')).toBe('-machine')
    expect(shellQuote('virt,highmem=on')).toBe('virt,highmem=on')
    expect(shellQuote('/Users/me/My VMs/a.qcow2')).toBe("'/Users/me/My VMs/a.qcow2'")
    expect(shellQuote("it's")).toBe("'it'\\''s'")
    expect(shellQuote('')).toBe("''")
  })

  it('puts each option on its own line', () => {
    expect(formatCommand('/q/qemu', ['-m', '2048', '-nographic'])).toBe(
      '/q/qemu \\\n  -m 2048 \\\n  -nographic',
    )
  })
})
