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
        :tabs="tabItems"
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
        <template #advanced><AdvancedTab /></template>
      </MTabs>
    </main>

    <footer v-if="saved" class="settings-window__footer">
      <p v-if="error" class="settings-window__error" role="alert" data-test="settings-error">
        {{ error }}
      </p>
      <span v-else-if="dirty" class="settings-window__status" data-test="settings-status">
        Unsaved changes
      </span>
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

    <MDialog
      :open="askingClose"
      title="Save your changes?"
      size="sm"
      persistent
      @dismiss="askingClose = false"
    >
      <p class="settings-window__ask">
        The settings of {{ saved?.name }} have unsaved changes.
        <template v-if="!canSave"> They can't be saved right now.</template>
      </p>
      <template #footer>
        <MButton variant="ghost" data-test="close-cancel" @click="askingClose = false">
          Cancel
        </MButton>
        <span class="settings-window__spacer" />
        <MButton data-test="close-discard" @click="closeWindow">Don't Save</MButton>
        <MButton
          v-if="canSave"
          variant="primary"
          :loading="saving"
          data-test="close-save"
          @click="saveAndClose"
        >
          Save
        </MButton>
      </template>
    </MDialog>
  </div>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapActions, mapState, mapWritableState } from 'pinia'
import { getCurrentWindow } from '@tauri-apps/api/window'
import OsIcon from './components/art/OsIcon.vue'
import AdvancedTab from './components/settings/tabs/AdvancedTab.vue'
import BootTab from './components/settings/tabs/BootTab.vue'
import DisplayTab from './components/settings/tabs/DisplayTab.vue'
import DrivesTab from './components/settings/tabs/DrivesTab.vue'
import GeneralTab from './components/settings/tabs/GeneralTab.vue'
import NetworkTab from './components/settings/tabs/NetworkTab.vue'
import SharingTab from './components/settings/tabs/SharingTab.vue'
import SystemTab from './components/settings/tabs/SystemTab.vue'
import MBadge from './components/ui/MBadge.vue'
import MButton from './components/ui/MButton.vue'
import MDialog from './components/ui/MDialog.vue'
import MTabs, { type TabItem } from './components/ui/MTabs.vue'
import MToastStack from './components/ui/MToastStack.vue'
import { SETTINGS_TABS, useSettingsStore } from './stores/settings'
import { useToastsStore } from './stores/toasts'
import { useVmsStore } from './stores/vms'
import { STATE_LABEL } from './vmState'

/** The settings window of one VM (its own Tauri window, label `settings-<id>`). */
export default defineComponent({
  name: 'SettingsApp',
  components: {
    AdvancedTab,
    BootTab,
    DisplayTab,
    DrivesTab,
    GeneralTab,
    MBadge,
    MButton,
    MDialog,
    MTabs,
    MToastStack,
    NetworkTab,
    OsIcon,
    SharingTab,
    SystemTab,
  },
  props: {
    vmId: { type: String, required: true },
  },
  data() {
    return {
      askingClose: false,
      /** Set once the window may close without asking. */
      closing: false,
      unlistenClose: null as (() => void) | null,
    }
  },
  computed: {
    ...mapState(useSettingsStore, [
      'changedTabs',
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
    tabItems(): TabItem[] {
      return SETTINGS_TABS.map((t) => ({
        ...t,
        marked: this.changedTabs.includes(t.id),
        markLabel: '(changed)',
      }))
    },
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
    window.addEventListener('keydown', this.onKeydown)
    await this.open(this.vmId)
    await this.guardClose()
  },
  beforeUnmount() {
    useVmsStore().unsubscribe()
    window.removeEventListener('keydown', this.onKeydown)
    this.unlistenClose?.()
  },
  methods: {
    ...mapActions(useSettingsStore, ['open', 'revert', 'refresh', 'save']),
    /** ⌘S (Ctrl+S elsewhere) saves. */
    onKeydown(event: KeyboardEvent) {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 's') {
        event.preventDefault()
        if (this.canSave) void this.onSave()
      }
    },
    /** Closing the window with unsaved changes asks first. */
    async guardClose() {
      try {
        this.unlistenClose = await getCurrentWindow().onCloseRequested((event) => {
          if (this.closing || !this.dirty) return
          event.preventDefault()
          this.askingClose = true
        })
      } catch {
        // Not in Tauri (browser preview, tests).
      }
    },
    closeWindow() {
      this.askingClose = false
      this.closing = true
      try {
        void getCurrentWindow()
          .destroy()
          .catch(() => {})
      } catch {
        // Not in Tauri.
      }
    },
    async saveAndClose() {
      await this.onSave()
      if (!this.dirty) this.closeWindow()
      else this.askingClose = false
    },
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
.settings-window__status {
  color: var(--text-muted);
  font-size: var(--text-sm);
}
.settings-window__ask {
  margin: 0;
}
.settings-window__error {
  margin: 0;
  color: var(--danger);
  font-size: var(--text-sm);
}
</style>
