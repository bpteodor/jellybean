<template>
  <section class="home">
    <LibraryEmptyState
      v-if="kind"
      :kind="kind"
      :install-hint="hostInfo?.install_hint ?? null"
      :min-version="minVersion"
      :current-version="hostVersion"
      :host-os="hostInfo?.os ?? 'macos'"
      :checking="hostLoading"
      @create="create"
      @recheck="refreshHost"
    />
    <MEmptyState
      v-else-if="ready"
      compact
      :title="`${vmCount} virtual machine${vmCount === 1 ? '' : 's'}`"
      description="Select a VM in the sidebar to see its details."
      data-test="home-select"
    />
  </section>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapActions, mapState } from 'pinia'
import LibraryEmptyState from '../components/shell/LibraryEmptyState.vue'
import MEmptyState from '../components/ui/MEmptyState.vue'
import { emptyKind, type EmptyKind } from '../components/shell/emptyKind'
import { useHostStore } from '../stores/host'
import { useLibraryStore } from '../stores/library'

export default defineComponent({
  name: 'HomeView',
  components: { LibraryEmptyState, MEmptyState },
  data() {
    return { loaded: false }
  },
  computed: {
    ...mapState(useHostStore, {
      hostInfo: 'info',
      hostLoading: 'loading',
      hostVersion: 'versionLabel',
    }),
    ...mapState(useLibraryStore, { vms: 'vms', libraryLoading: 'loading' }),
    vmCount(): number {
      return this.vms.length
    },
    ready(): boolean {
      return this.loaded && !this.libraryLoading
    },
    kind(): EmptyKind | null {
      if (!this.ready) return null
      return emptyKind(this.hostInfo, this.vmCount)
    },
    minVersion(): string {
      const v = this.hostInfo?.min_version
      return v ? `${v.major}.${v.minor}` : ''
    },
  },
  async mounted() {
    const pending: Promise<unknown>[] = [this.ensureLibrary()]
    pending.push(this.ensureHost())
    await Promise.all(pending)
    this.loaded = true
  },
  methods: {
    ...mapActions(useHostStore, { refreshHost: 'refresh', ensureHost: 'ensureLoaded' }),
    ...mapActions(useLibraryStore, { ensureLibrary: 'ensureLoaded' }),
    create() {
      // The create wizard arrives in M4; until then the Library page holds the create form.
      void this.$router.push('/library')
    },
  },
})
</script>

<style scoped>
.home {
  display: flex;
  flex-direction: column;
  justify-content: center;
  min-height: 100%;
}
</style>
