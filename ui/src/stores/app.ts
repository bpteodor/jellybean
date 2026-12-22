import { defineStore } from 'pinia'
import { call } from '../api'
import { commands } from '../bindings'

export const useAppStore = defineStore('app', {
  state: () => ({
    appVersion: '' as string,
  }),
  getters: {
    versionLabel: (state): string => (state.appVersion ? `v${state.appVersion}` : ''),
  },
  actions: {
    setAppVersion(version: string) {
      this.appVersion = version
    },
    /** Asks the backend for its version (proves the IPC pipeline end to end). */
    async loadAppVersion() {
      try {
        this.appVersion = await call(commands.appVersion)
      } catch (error) {
        console.error('app_version failed', error)
      }
    },
  },
})
