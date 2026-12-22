<template>
  <div class="shell" :class="{ 'shell--mac': mac }">
    <aside class="sidebar">
      <div class="sidebar__titlebar" data-tauri-drag-region>
        <AppMark v-if="!mac" :size="20" />
      </div>
      <nav class="sidebar__nav" aria-label="Pages">
        <router-link to="/">VMs</router-link>
        <p class="sidebar__heading">Preview pages</p>
        <router-link to="/library">Library</router-link>
        <router-link to="/host">Host</router-link>
        <router-link v-if="isDev" to="/gallery">Gallery</router-link>
      </nav>
      <footer class="sidebar__footer">Jellybean {{ versionLabel }}</footer>
    </aside>
    <div class="pane">
      <AppToolbar
        :title="pageTitle"
        settings-disabled-reason="coming with the settings editor"
        @new-vm="newVm"
      />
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
import MToastStack from './components/ui/MToastStack.vue'
import { isMac } from './platform'

const PAGE_TITLES: Record<string, string> = {
  home: 'Virtual Machines',
  library: 'Library (preview)',
  host: 'Host',
  gallery: 'Component gallery',
}

export default defineComponent({
  name: 'App',
  components: { AppMark, AppToolbar, MToastStack },
  data() {
    return { isDev: import.meta.env.DEV, mac: isMac() }
  },
  computed: {
    ...mapState(useAppStore, ['versionLabel']),
    pageTitle(): string {
      return PAGE_TITLES[String(this.$route.name ?? '')] ?? 'Jellybean'
    },
  },
  created() {
    void this.loadAppVersion()
    void this.listen()
    void this.listenRunner()
  },
  methods: {
    ...mapActions(useAppStore, ['loadAppVersion']),
    ...mapActions(useOpsStore, ['listen']),
    ...mapActions(useRunnerStore, { listenRunner: 'listen' }),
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
  display: flex;
  flex-direction: column;
  width: 240px;
  flex: none;
  border-right: 1px solid var(--border);
  background: var(--surface-sunken);
  user-select: none;
  -webkit-user-select: none;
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
