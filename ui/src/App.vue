<template>
  <div class="app">
    <nav class="nav">
      <span class="brand">Jellybean</span>
      <router-link to="/">VMs</router-link>
      <router-link to="/library">Library</router-link>
      <router-link to="/host">Host</router-link>
      <router-link v-if="isDev" to="/gallery">Gallery</router-link>
    </nav>
    <main class="content">
      <router-view />
    </main>
    <MToastStack />
    <footer class="footer">
      <span>Jellybean {{ versionLabel }}</span>
    </footer>
  </div>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapActions, mapState } from 'pinia'
import { useAppStore } from './stores/app'
import { useOpsStore } from './stores/ops'
import { useRunnerStore } from './stores/runner'
import MToastStack from './components/ui/MToastStack.vue'

export default defineComponent({
  name: 'App',
  components: { MToastStack },
  data() {
    return { isDev: import.meta.env.DEV }
  },
  computed: {
    ...mapState(useAppStore, ['versionLabel']),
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
  },
})
</script>

<style scoped>
.app {
  display: flex;
  flex-direction: column;
  height: 100%;
}
.nav {
  display: flex;
  gap: 16px;
  align-items: center;
  padding: 10px 20px;
  border-bottom: 1px solid var(--border);
  background: var(--surface);
}
.nav a {
  color: var(--muted);
  text-decoration: none;
}
.nav a.router-link-exact-active {
  color: var(--text);
  font-weight: 600;
}
.brand {
  font-weight: 700;
  margin-right: 8px;
}
.content {
  flex: 1;
  padding: 24px 32px;
  overflow: auto;
}
.footer {
  padding: 6px 20px;
  font-size: 12px;
  color: var(--muted);
  border-top: 1px solid var(--border);
  background: var(--surface);
}
</style>
