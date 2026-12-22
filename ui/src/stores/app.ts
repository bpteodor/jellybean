import { defineStore } from 'pinia'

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
  },
})
