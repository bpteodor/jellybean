<template>
  <div class="shell" :class="{ 'shell--mac': mac, 'shell--narrow': narrow }">
    <div
      v-if="narrow && overlayOpen"
      class="shell__scrim"
      data-test="scrim"
      @click="toggleOverlay(false)"
    />
    <aside
      v-show="sidebarVisible"
      class="sidebar"
      :class="{ 'sidebar--overlay': narrow }"
      :style="{ width: `${sidebarWidth}px` }"
      data-test="sidebar"
    >
      <div class="sidebar__titlebar" data-tauri-drag-region>
        <AppMark v-if="!mac" :size="20" />
      </div>
      <nav class="sidebar__nav" aria-label="Sidebar">
        <VmSidebarList />
        <p class="sidebar__heading">Preview pages</p>
        <router-link to="/library">Library</router-link>
        <router-link to="/host">Host</router-link>
        <router-link v-if="isDev" to="/gallery">Gallery</router-link>
      </nav>
      <footer class="sidebar__footer">Jellybean {{ versionLabel }}</footer>
      <SidebarResizer
        v-if="!narrow"
        :width="sidebarWidth"
        :min="sidebarMin"
        :max="sidebarMax"
        :default-width="sidebarDefault"
        @update:width="setSidebarWidth"
      />
    </aside>
    <div class="pane">
      <AppToolbar
        :title="pageTitle"
        :can-start="selectedState !== null && isStoppedState(selectedState)"
        :can-stop="selectedState === 'running' || selectedState === 'paused'"
        settings-disabled-reason="coming with the settings editor"
        @new-vm="newVm"
        @start="startSelected"
        @stop="stopSelected"
      >
        <template #lead>
          <MIconButton
            v-if="narrow"
            label="Show sidebar"
            toggle
            :active="overlayOpen"
            data-test="sidebar-toggle"
            @click="toggleOverlay()"
          >
            <PanelLeft />
          </MIconButton>
        </template>
      </AppToolbar>
      <main class="content">
        <router-view />
      </main>
    </div>
    <MToastStack />
  </div>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapActions, mapState } from 'pinia'
import { useAppStore } from './stores/app'
import { useOpsStore } from './stores/ops'
import { useRunnerStore } from './stores/runner'
import AppMark from './components/art/AppMark.vue'
import AppToolbar from './components/shell/AppToolbar.vue'
import SidebarResizer from './components/shell/SidebarResizer.vue'
import VmSidebarList from './components/sidebar/VmSidebarList.vue'
import { useLibraryStore } from './stores/library'
import MIconButton from './components/ui/MIconButton.vue'
import { PanelLeft } from 'lucide-vue-next'
import { SIDEBAR_DEFAULT, SIDEBAR_MAX, SIDEBAR_MIN, useLayoutStore } from './stores/layout'
import MToastStack from './components/ui/MToastStack.vue'
import { isMac } from './platform'
import { toApiError } from './api'
import { useToastsStore } from './stores/toasts'
import { isStoppedState } from './vmState'
import type { DotState } from './components/ui/MStatusDot.vue'

const PAGE_TITLES: Record<string, string> = {
  home: 'Virtual Machines',
  library: 'Library (preview)',
  host: 'Host',
  gallery: 'Component gallery',
  vm: 'Virtual Machine',
}

export default defineComponent({
  name: 'App',
  components: {
    AppMark,
    AppToolbar,
    MIconButton,
    MToastStack,
    PanelLeft,
    SidebarResizer,
    VmSidebarList,
  },
  data() {
    return {
      isDev: import.meta.env.DEV,
      mac: isMac(),
      sidebarMin: SIDEBAR_MIN,
      sidebarMax: SIDEBAR_MAX,
      sidebarDefault: SIDEBAR_DEFAULT,
    }
  },
  computed: {
    ...mapState(useAppStore, ['versionLabel']),
    ...mapState(useLayoutStore, ['sidebarWidth', 'narrow', 'overlayOpen', 'sidebarVisible']),
    ...mapState(useLibraryStore, ['vms']),
    ...mapState(useRunnerStore, ['runOf']),
    selectedId(): string | null {
      const id = this.$route.params.id
      return this.$route.name === 'vm' && typeof id === 'string' ? id : null
    },
    selectedName(): string | null {
      const id = this.selectedId
      return id ? (this.vms.find((v) => v.config?.id === id)?.config?.name ?? null) : null
    },
    selectedState(): DotState | null {
      return this.selectedName && this.selectedId ? this.runOf(this.selectedId).state.state : null
    },
    pageTitle(): string {
      if (this.selectedName) return this.selectedName
      return PAGE_TITLES[String(this.$route.name ?? '')] ?? 'Jellybean'
    },
  },
  watch: {
    $route() {
      this.toggleOverlay(false)
    },
  },
  created() {
    window.addEventListener('resize', this.onResize)
    this.onResize()
    void this.loadAppVersion()
    void this.ensureLibrary()
    void this.listen()
    void this.listenRunner()
  },
  unmounted() {
    window.removeEventListener('resize', this.onResize)
  },
  methods: {
    ...mapActions(useAppStore, ['loadAppVersion']),
    ...mapActions(useOpsStore, ['listen']),
    ...mapActions(useRunnerStore, { listenRunner: 'listen' }),
    ...mapActions(useLibraryStore, { ensureLibrary: 'ensureLoaded' }),
    ...mapActions(useLayoutStore, ['setSidebarWidth', 'setWindowWidth', 'toggleOverlay']),
    onResize() {
      this.setWindowWidth(window.innerWidth)
    },
    isStoppedState,
    ...mapActions(useRunnerStore, { runStart: 'start', runShutDown: 'shutDown' }),
    ...mapActions(useToastsStore, { toast: 'push' }),
    async startSelected() {
      const id = this.selectedId
      if (!id) return
      try {
        await this.runStart(id)
      } catch (error) {
        this.toast({
          kind: 'error',
          title: `Could not start ${this.selectedName}`,
          message: toApiError(error).message,
        })
      }
    },
    async stopSelected() {
      const id = this.selectedId
      const name = this.selectedName
      if (!id) return
      try {
        if ((await this.runShutDown(id)) === 'timed_out') {
          this.toast({
            kind: 'warning',
            title: `${name} did not shut down`,
            message: 'The guest ignored the request. Use Force stop on its page.',
          })
        }
      } catch (error) {
        this.toast({
          kind: 'error',
          title: `Could not shut down ${name}`,
          message: toApiError(error).message,
        })
      }
    },
    newVm() {
      // The create wizard arrives in M4; until then the Library page holds the create form.
      void this.$router.push('/library')
    },
  },
})
</script>

<style scoped>
.shell {
  --toolbar-height: 52px;
  display: flex;
  height: 100%;
}
.sidebar {
  position: relative;
  display: flex;
  flex-direction: column;
  flex: none;
  border-right: 1px solid var(--border);
  background: var(--surface-sunken);
  user-select: none;
  -webkit-user-select: none;
}
.sidebar--overlay {
  position: fixed;
  top: 0;
  bottom: 0;
  left: 0;
  z-index: var(--z-dropdown);
  box-shadow: var(--shadow-lg);
}
.shell__scrim {
  position: fixed;
  inset: 0;
  z-index: var(--z-dropdown);
  background: var(--overlay);
}
.sidebar__titlebar {
  display: flex;
  align-items: center;
  height: var(--toolbar-height);
  padding: 0 var(--space-4);
  flex: none;
}
.sidebar__nav {
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 0 var(--space-2);
  flex: 1;
  overflow: auto;
}
.sidebar__nav a {
  padding: 6px var(--space-3);
  border-radius: var(--radius-md);
  color: var(--text);
  text-decoration: none;
  font-size: var(--text-base);
}
.sidebar__nav a:hover {
  background: var(--surface-hover);
}
.sidebar__nav a.router-link-exact-active {
  background: var(--surface-active);
  font-weight: var(--weight-semibold);
}
.sidebar__heading {
  margin: var(--space-4) var(--space-3) var(--space-1);
  font-size: var(--text-xs);
  font-weight: var(--weight-semibold);
  text-transform: uppercase;
  letter-spacing: 0.06em;
  color: var(--text-faint);
}
.sidebar__footer {
  padding: var(--space-2) var(--space-4);
  font-size: var(--text-xs);
  color: var(--text-faint);
}
.pane {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-width: 0;
}
.content {
  flex: 1;
  padding: var(--space-6) var(--space-8);
  overflow: auto;
}
</style>
