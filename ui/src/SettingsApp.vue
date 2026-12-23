<template>
  <div class="settings-window" data-test="settings-window">
    <header v-if="saved" class="settings-window__header">
      <OsIcon :os="saved.os" :icon="saved.icon" :size="36" />
      <div class="settings-window__heading">
        <h1 class="settings-window__title">{{ saved.name }}</h1>
        <span class="settings-window__sub">
          <MBadge :tone="saved.arch === 'aarch64' ? 'arm' : 'x86'">{{ archShort }}</MBadge>
          {{ stateText }}
        </span>
      </div>
    </header>

    <p v-if="locked" class="settings-window__locked" role="status" data-test="settings-locked">
      {{ saved?.name }} is running. Shut it down to change its settings — notes can be edited any
      time.
    </p>

    <main class="settings-window__main">
      <p v-if="!loaded" class="settings-window__message">Loading…</p>
      <p v-else-if="missing" class="settings-window__message" data-test="settings-missing">
        This VM is no longer in the library.
      </p>
      <MTabs
        v-else
        v-model="tab"
        :tabs="tabs"
        orientation="vertical"
        aria-label="Settings sections"
        class="settings-window__tabs"
      >
        <template #general><GeneralTab /></template>
        <template #system><SystemTab /></template>
        <template #boot><BootTab /></template>
        <template #drives><DrivesTab /></template>
        <template #display><DisplayTab /></template>
        <template #network><NetworkTab /></template>
        <template #sharing><SharingTab /></template>
        <template #advanced><PlannedTab text="Advanced settings come next." /></template>
      </MTabs>
    </main>

    <footer v-if="saved" class="settings-window__footer">
      <p v-if="error" class="settings-window__error" role="alert" data-test="settings-error">
        {{ error }}
      </p>
      <span class="settings-window__spacer" />
      <MButton :disabled="!dirty || saving" data-test="settings-revert" @click="revert">
        Revert
      </MButton>
      <MButton
        variant="primary"
        :loading="saving"
        :disabled="!canSave"
        data-test="settings-save"
        @click="onSave"
      >
        Save
      </MButton>
    </footer>
    <MToastStack />
  </div>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapActions, mapState, mapWritableState } from 'pinia'
import { getCurrentWindow } from '@tauri-apps/api/window'
import OsIcon from './components/art/OsIcon.vue'
import BootTab from './components/settings/tabs/BootTab.vue'
import DisplayTab from './components/settings/tabs/DisplayTab.vue'
import DrivesTab from './components/settings/tabs/DrivesTab.vue'
import GeneralTab from './components/settings/tabs/GeneralTab.vue'
import NetworkTab from './components/settings/tabs/NetworkTab.vue'
import PlannedTab from './components/settings/tabs/PlannedTab.vue'
import SharingTab from './components/settings/tabs/SharingTab.vue'
import SystemTab from './components/settings/tabs/SystemTab.vue'
import MBadge from './components/ui/MBadge.vue'
import MButton from './components/ui/MButton.vue'
import MTabs from './components/ui/MTabs.vue'
import MToastStack from './components/ui/MToastStack.vue'
import { SETTINGS_TABS, useSettingsStore } from './stores/settings'
import { useToastsStore } from './stores/toasts'
import { useVmsStore } from './stores/vms'
import { STATE_LABEL } from './vmState'

/** The settings window of one VM (its own Tauri window, label `settings-<id>`). */
export default defineComponent({
  name: 'SettingsApp',
  components: {
    BootTab,
    DisplayTab,
    DrivesTab,
    GeneralTab,
    MBadge,
    MButton,
    MTabs,
    MToastStack,
    NetworkTab,
    OsIcon,
    PlannedTab,
    SharingTab,
    SystemTab,
  },
  props: {
    vmId: { type: String, required: true },
  },
  data() {
    return { tabs: SETTINGS_TABS }
  },
  computed: {
    ...mapState(useSettingsStore, [
      'saved',
      'locked',
      'missing',
      'dirty',
      'canSave',
      'saving',
      'error',
    ]),
    ...mapWritableState(useSettingsStore, ['tab']),
    ...mapState(useVmsStore, ['loaded', 'entryOf', 'runOf']),
    /** The config as the library has it now (changes when another window saves). */
    libraryConfig(): string {
      return JSON.stringify(this.entryOf(this.vmId)?.config ?? null)
    },
    archShort(): string {
      return this.saved?.arch === 'aarch64' ? 'ARM' : 'x86'
    },
    stateText(): string {
      return STATE_LABEL[this.runOf(this.vmId).state.state]
    },
  },
  watch: {
    libraryConfig() {
      this.refresh()
    },
    'saved.name'(name: string | undefined) {
      if (name) this.setTitle(`${name} — Settings`)
    },
  },
  async mounted() {
    const vms = useVmsStore()
    void vms.ensureHost()
    void vms.subscribe()
    await this.open(this.vmId)
  },
  beforeUnmount() {
    useVmsStore().unsubscribe()
  },
  methods: {
    ...mapActions(useSettingsStore, ['open', 'revert', 'refresh', 'save']),
    async onSave() {
      const name = this.saved?.name
      if (await this.save()) {
        useToastsStore().push({ kind: 'success', title: `Saved the settings of ${name}` })
      }
    },
    setTitle(title: string) {
      document.title = title
      try {
        void getCurrentWindow()
          .setTitle(title)
          .catch(() => {})
      } catch {
        // Not in Tauri (browser preview, tests).
      }
    },
  },
})
</script>

<style scoped>
.settings-window {
  display: flex;
  flex-direction: column;
  height: 100vh;
  background: var(--bg);
}
.settings-window__header {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  padding: var(--space-4) var(--space-5);
  border-bottom: 1px solid var(--border);
  background: var(--surface-raised);
}
.settings-window__heading {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}
.settings-window__title {
  margin: 0;
  overflow: hidden;
  font-size: var(--text-lg);
  text-overflow: ellipsis;
  white-space: nowrap;
}
.settings-window__sub {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  color: var(--text-muted);
  font-size: var(--text-sm);
}
.settings-window__locked {
  margin: 0;
  padding: var(--space-2) var(--space-5);
  border-bottom: 1px solid var(--border);
  background: var(--warning-soft);
  font-size: var(--text-sm);
}
.settings-window__main {
  display: flex;
  flex: 1;
  min-height: 0;
}
.settings-window__tabs {
  flex: 1;
  min-height: 0;
}
.settings-window__message {
  margin: auto;
  color: var(--text-muted);
}
.settings-window__footer {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  padding: var(--space-3) var(--space-5);
  border-top: 1px solid var(--border);
  background: var(--surface-raised);
}
.settings-window__spacer {
  flex: 1;
}
.settings-window__error {
  margin: 0;
  color: var(--danger);
  font-size: var(--text-sm);
}
</style>
