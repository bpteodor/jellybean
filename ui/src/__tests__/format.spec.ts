import { describe, expect, it } from 'vitest'
import { formatBytes, osLabel } from '../format'

describe('format', () => {
  it('formats byte counts', () => {
    expect(formatBytes(512)).toBe('512 bytes')
    expect(formatBytes(2 * 1024 ** 3)).toBe('2 GB')
    expect(formatBytes(1.5 * 1024 ** 3)).toBe('1.5 GB')
    expect(formatBytes(null)).toBe('unknown')
  })

  it('labels OS kinds', () => {
    expect(osLabel('windows')).toBe('Windows')
  })
})
