import { defineStore } from 'pinia'
import { call, toApiError, type ApiError } from '../api'
import { commands, type HostInfo_Serialize } from '../bindings'

export type HostInfo = HostInfo_Serialize

export const useHostStore = defineStore('host', {
  state: () => ({
    info: null as HostInfo | null,
    loading: false,
    error: null as ApiError | null,
  }),
  getters: {
    versionLabel(state): string {
      const v = state.info?.version
      return v ? `${v.major}.${v.minor}.${v.patch}` : ''
    },
  },
  actions: {
    /** Runs host detection again (spawns QEMU a few times, so it takes a moment). */
    async refresh() {
      this.loading = true
      this.error = null
      try {
        this.info = await call(commands.hostInfo)
      } catch (error) {
        this.error = toApiError(error)
      } finally {
        this.loading = false
      }
    },
  },
})
