<template>
  <div v-if="draft" class="tab">
    <p class="sharing__note" data-test="sharing-note">
      Shared folders are saved with the VM, but the guest can't see them yet: connecting them comes
      with a later update.
    </p>
    <p v-if="!draft.shared_dirs.length" class="tab__empty">No folders shared.</p>
    <ul v-else class="sharing">
      <li
        v-for="(dir, index) in draft.shared_dirs"
        :key="index"
        class="sharing__item"
        :data-test="`share-${index}`"
      >
        <Folder aria-hidden="true" />
        <code class="sharing__path" :title="dir.host_path">{{ dir.host_path }}</code>
        <MTextInput
          v-model="dir.tag"
          :aria-label="`Mount tag of ${dir.host_path}`"
          placeholder="tag"
          :error="issues[`share-${index}`] ?? ''"
          :disabled="locked"
        />
        <MToggle v-model="dir.read_only" label="Read-only" :disabled="locked" />
        <MIconButton
          :label="`Stop sharing ${dir.host_path}`"
          size="sm"
          :disabled="locked"
          @click="removeSharedDir(index)"
        >
          <Trash2 />
        </MIconButton>
      </li>
    </ul>
    <div>
      <MButton size="sm" :disabled="locked" data-test="add-share" @click="choose">
        <template #icon><Plus /></template>
        Share a folder…
      </MButton>
    </div>
    <p class="tab__hint">The tag is the name the guest will mount the folder by.</p>
  </div>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapActions, mapState } from 'pinia'
import { open } from '@tauri-apps/plugin-dialog'
import { Folder, Plus, Trash2 } from 'lucide-vue-next'
import { useSettingsStore } from '../../../stores/settings'
import MButton from '../../ui/MButton.vue'
import MIconButton from '../../ui/MIconButton.vue'
import MTextInput from '../../ui/MTextInput.vue'
import MToggle from '../../ui/MToggle.vue'

/** Host folders shared with the guest: path, mount tag, read-only. */
export default defineComponent({
  name: 'SharingTab',
  components: { Folder, MButton, MIconButton, MTextInput, MToggle, Plus, Trash2 },
  computed: {
    ...mapState(useSettingsStore, ['draft', 'locked', 'issues']),
  },
  methods: {
    ...mapActions(useSettingsStore, ['addSharedDir', 'removeSharedDir']),
    async choose() {
      const path = await open({ multiple: false, directory: true })
      if (typeof path === 'string') this.addSharedDir(path)
    },
  },
})
</script>

<style src="./tab.css" scoped></style>
<style scoped>
.sharing__note {
  margin: 0;
  padding: var(--space-2) var(--space-3);
  border-radius: var(--radius-sm);
  background: var(--sand);
  color: var(--on-sand);
  font-size: var(--text-sm);
}
.sharing {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}
.sharing__item {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr) 140px auto auto;
  align-items: center;
  gap: var(--space-3);
  padding: var(--space-2) var(--space-3);
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  background: var(--surface-raised);
}
.sharing__item > svg {
  width: 18px;
  height: 18px;
  color: var(--text-muted);
}
.sharing__path {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>
