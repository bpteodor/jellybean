<template>
  <div class="settings-panel" data-test="settings-panel">
    <p v-if="locked" class="settings-panel__locked" role="status" data-test="settings-locked">
      {{ saved?.name }} is running. Shut it down to change its settings — notes can be edited any
      time.
    </p>

    <p v-if="!loaded" class="settings-panel__message">Loading…</p>
    <p v-else-if="missing" class="settings-panel__message" data-test="settings-missing">
      This VM is no longer in the library.
    </p>
    <MTabs
      v-else
      v-model="tab"
      :tabs="tabItems"
      orientation="vertical"
      aria-label="Settings sections"
      class="settings-panel__tabs"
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

    <footer v-if="saved" class="settings-panel__footer">
      <p v-if="error" class="settings-panel__error" role="alert" data-test="settings-error">
        {{ error }}
      </p>
      <span v-else-if="dirty" class="settings-panel__status" data-test="settings-status">
        Unsaved changes
      </span>
      <span class="settings-panel__spacer" />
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
  </div>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapActions, mapState, mapWritableState } from 'pinia'
import AdvancedTab from './tabs/AdvancedTab.vue'
import BootTab from './tabs/BootTab.vue'
import DisplayTab from './tabs/DisplayTab.vue'
import DrivesTab from './tabs/DrivesTab.vue'
import GeneralTab from './tabs/GeneralTab.vue'
import NetworkTab from './tabs/NetworkTab.vue'
import SharingTab from './tabs/SharingTab.vue'
import SystemTab from './tabs/SystemTab.vue'
import MButton from '../ui/MButton.vue'
import MTabs, { type TabItem } from '../ui/MTabs.vue'
import { SETTINGS_TABS, useSettingsStore } from '../../stores/settings'
import { useToastsStore } from '../../stores/toasts'
import { useVmsStore } from '../../stores/vms'

/**
 * The settings editor of one VM, shown as the Settings tab of its page. The draft lives in
 * the settings store, so it survives switching to another tab of the same VM.
 */
export default defineComponent({
  name: 'VmSettingsPanel',
  components: {
    AdvancedTab,
    BootTab,
    DisplayTab,
    DrivesTab,
    GeneralTab,
    MButton,
    MTabs,
    NetworkTab,
    SharingTab,
    SystemTab,
  },
  props: {
    vmId: { type: String, required: true },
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
    ...mapState(useVmsStore, ['loaded', 'entryOf']),
    tabItems(): TabItem[] {
      return SETTINGS_TABS.map((t) => ({
        ...t,
        marked: this.changedTabs.includes(t.id),
        markLabel: '(changed)',
      }))
    },
    /** The config as the library has it now (changes when it is saved or changed elsewhere). */
    libraryConfig(): string {
      return JSON.stringify(this.entryOf(this.vmId)?.config ?? null)
    },
  },
  watch: {
    libraryConfig() {
      this.refresh()
    },
    vmId(id: string) {
      void this.open(id)
    },
  },
  mounted() {
    window.addEventListener('keydown', this.onKeydown)
    void this.ensureHost()
    // Back on the tab for the same VM: keep the draft (refresh takes outside changes
    // when nothing is being edited).
    if (useSettingsStore().vmId === this.vmId) this.refresh()
    else void this.open(this.vmId)
  },
  beforeUnmount() {
    window.removeEventListener('keydown', this.onKeydown)
  },
  methods: {
    ...mapActions(useSettingsStore, ['open', 'revert', 'refresh', 'save']),
    ...mapActions(useVmsStore, ['ensureHost']),
    /** ⌘S (Ctrl+S elsewhere) saves. */
    onKeydown(event: KeyboardEvent) {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 's') {
        event.preventDefault()
        if (this.canSave) void this.onSave()
      }
    },
    async onSave() {
      const name = this.saved?.name
      if (await this.save()) {
        useToastsStore().push({ kind: 'success', title: `Saved the settings of ${name}` })
      }
    },
  },
})
</script>

<style scoped>
.settings-panel {
  display: flex;
  flex-direction: column;
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
  background: var(--surface-raised);
  overflow: hidden;
}
.settings-panel__locked {
  margin: 0;
  padding: var(--space-2) var(--space-5);
  border-bottom: 1px solid var(--border);
  background: var(--warning-soft);
  font-size: var(--text-sm);
}
.settings-panel__tabs {
  min-height: 460px;
}
.settings-panel__message {
  margin: var(--space-8) auto;
  color: var(--text-muted);
}
.settings-panel__footer {
  position: sticky;
  bottom: 0;
  display: flex;
  align-items: center;
  gap: var(--space-2);
  padding: var(--space-3) var(--space-5);
  border-top: 1px solid var(--border);
  background: var(--surface-raised);
}
.settings-panel__spacer {
  flex: 1;
}
.settings-panel__status {
  color: var(--text-muted);
  font-size: var(--text-sm);
}
.settings-panel__error {
  margin: 0;
  color: var(--danger);
  font-size: var(--text-sm);
}
</style>
