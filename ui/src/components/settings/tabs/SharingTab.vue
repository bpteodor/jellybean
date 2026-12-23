<template>
  <div v-if="draft" class="tab">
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
    <section
      v-if="draft.shared_dirs.length"
      class="sharing__mount"
      aria-label="How to mount"
      data-test="mount-help"
    >
      <h3 class="sharing__heading">How to mount in the guest</h3>
      <p v-if="caveat" class="sharing__note" data-test="mount-caveat">{{ caveat }}</p>
      <template v-if="draft.os !== 'windows'">
        <div
          v-for="(dir, index) in draft.shared_dirs"
          :key="index"
          class="sharing__command"
          :data-test="`mount-${index}`"
        >
          <template v-if="validTag(index, dir.tag)">
            <code class="sharing__line">{{ mountCommand(dir.tag, dir.read_only) }}</code>
            <MButton size="sm" :data-test="`copy-mount-${index}`" @click="copy(index, 'mount')">
              <template #icon><Copy /></template>
              {{ copied === `${index}:mount` ? 'Copied' : 'Copy' }}
            </MButton>
            <code class="sharing__line sharing__line--muted">{{
              fstabLine(dir.tag, dir.read_only)
            }}</code>
            <MButton size="sm" :data-test="`copy-fstab-${index}`" @click="copy(index, 'fstab')">
              <template #icon><Copy /></template>
              {{ copied === `${index}:fstab` ? 'Copied' : 'Copy' }}
            </MButton>
          </template>
          <span v-else class="tab__hint">Give {{ dir.host_path }} a valid tag first.</span>
        </div>
        <p class="tab__hint">
          The first line mounts the folder now; add the second to <code>/etc/fstab</code> to mount
          it on every boot. New or changed folders reach the guest when the VM next starts.
        </p>
      </template>
    </section>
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
import { Copy, Folder, Plus, Trash2 } from 'lucide-vue-next'
import { copyText } from '../../../format'
import { fstabLine, mountCaveat, mountCommand } from '../../../mount9p'
import { useSettingsStore } from '../../../stores/settings'
import MButton from '../../ui/MButton.vue'
import MIconButton from '../../ui/MIconButton.vue'
import MTextInput from '../../ui/MTextInput.vue'
import MToggle from '../../ui/MToggle.vue'

/** Host folders shared with the guest: path, mount tag, read-only. */
export default defineComponent({
  name: 'SharingTab',
  components: { Copy, Folder, MButton, MIconButton, MTextInput, MToggle, Plus, Trash2 },
  data() {
    return {
      /** `<index>:mount` or `<index>:fstab` just copied, for the button's label. */
      copied: '',
    }
  },
  computed: {
    ...mapState(useSettingsStore, ['draft', 'locked', 'issues']),
    caveat(): string | null {
      return this.draft ? mountCaveat(this.draft.os) : null
    },
  },
  methods: {
    ...mapActions(useSettingsStore, ['addSharedDir', 'removeSharedDir']),
    mountCommand,
    fstabLine,
    validTag(index: number, tag: string): boolean {
      return !!tag && !this.issues[`share-${index}`]
    },
    async copy(index: number, which: 'mount' | 'fstab') {
      const dir = this.draft?.shared_dirs[index]
      if (!dir) return
      const text =
        which === 'mount' ? mountCommand(dir.tag, dir.read_only) : fstabLine(dir.tag, dir.read_only)
      await copyText(text)
      this.copied = `${index}:${which}`
    },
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
.sharing__heading {
  margin: var(--space-2) 0 0;
  font-size: var(--text-sm);
  font-weight: 600;
}
.sharing__mount {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}
.sharing__command {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  align-items: center;
  gap: var(--space-2);
}
.sharing__line {
  overflow-x: auto;
  padding: var(--space-1) var(--space-2);
  border-radius: var(--radius-sm);
  background: var(--surface-sunken);
  font-family: var(--font-mono);
  font-size: var(--text-xs);
  white-space: nowrap;
}
.sharing__line--muted {
  color: var(--text-muted);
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
