<template>
  <MDialog :open="open" title="Preferences" size="lg" @update:open="$emit('update:open', $event)">
    <MTabs
      v-if="open"
      v-model="tab"
      :tabs="tabs"
      orientation="vertical"
      aria-label="Preferences sections"
      class="prefs-dialog__tabs"
    >
      <template #general><GeneralPrefs /></template>
      <template #behaviour><BehaviourPrefs /></template>
      <template #library><LibraryPrefs /></template>
      <template #qemu><QemuPrefs /></template>
      <template #network><NetworkPrefs /></template>
    </MTabs>
    <p
      v-if="error && (tab === 'general' || tab === 'behaviour')"
      class="prefs-dialog__error"
      role="alert"
    >
      {{ error }}
    </p>
  </MDialog>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapActions, mapState } from 'pinia'
import { useLayoutStore } from '../../stores/layout'
import { usePrefsStore } from '../../stores/prefs'
import { useVmsStore } from '../../stores/vms'
import MDialog from '../ui/MDialog.vue'
import MTabs, { type TabItem } from '../ui/MTabs.vue'
import BehaviourPrefs from './BehaviourPrefs.vue'
import GeneralPrefs from './GeneralPrefs.vue'
import LibraryPrefs from './LibraryPrefs.vue'
import NetworkPrefs from './NetworkPrefs.vue'
import QemuPrefs from './QemuPrefs.vue'

export type PrefsTab = 'general' | 'behaviour' | 'library' | 'qemu' | 'network'

/** The app's Preferences (⌘,). Every change is saved at once; there is no Save button. */
export default defineComponent({
  name: 'PreferencesDialog',
  components: {
    BehaviourPrefs,
    GeneralPrefs,
    LibraryPrefs,
    MDialog,
    MTabs,
    NetworkPrefs,
    QemuPrefs,
  },
  props: {
    open: { type: Boolean, required: true },
  },
  emits: {
    'update:open': (value: boolean) => typeof value === 'boolean',
  },
  data() {
    return {
      tab: useLayoutStore().prefsTab,
      tabs: [
        { id: 'general', label: 'General' },
        { id: 'behaviour', label: 'Behaviour' },
        { id: 'library', label: 'Library' },
        { id: 'qemu', label: 'QEMU' },
        { id: 'network', label: 'Network' },
      ] as TabItem[],
    }
  },
  computed: {
    ...mapState(usePrefsStore, ['error']),
  },
  watch: {
    open(open: boolean) {
      if (!open) return
      this.tab = useLayoutStore().prefsTab
      void this.load()
      void this.ensureHost()
    },
  },
  methods: {
    ...mapActions(usePrefsStore, ['load']),
    ...mapActions(useVmsStore, ['ensureHost']),
  },
})
</script>

<style scoped>
.prefs-dialog__tabs {
  min-height: 360px;
}
.prefs-dialog__error {
  margin: var(--space-3) 0 0;
  color: var(--danger);
  font-size: var(--text-sm);
}
</style>
