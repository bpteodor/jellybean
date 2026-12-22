import { beforeEach, describe, expect, it } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { useAppStore } from '../stores/app'

describe('useAppStore', () => {
  beforeEach(() => setActivePinia(createPinia()))

  it('has no version label until a version is set', () => {
    const store = useAppStore()
    expect(store.versionLabel).toBe('')
    store.setAppVersion('0.1.0')
    expect(store.versionLabel).toBe('v0.1.0')
  })
})
