<template>
  <header class="toolbar" data-tauri-drag-region>
    <div class="toolbar__lead" data-tauri-drag-region>
      <slot name="lead" />
      <h1 class="toolbar__title" data-tauri-drag-region>{{ title }}</h1>
    </div>
    <div class="toolbar__actions">
      <MTooltip text="New VM" placement="bottom">
        <MIconButton label="New VM" data-test="tb-new" @click="$emit('new-vm')"
          ><Plus
        /></MIconButton>
      </MTooltip>
      <MTooltip text="Import" placement="bottom">
        <MIconButton label="Import" data-test="tb-import" @click="openImport"
          ><PackageOpen
        /></MIconButton>
      </MTooltip>
      <span class="toolbar__sep" aria-hidden="true" />
      <MTooltip :text="startHint" placement="bottom">
        <MIconButton
          label="Start"
          :disabled="!canStart"
          data-test="tb-start"
          @click="$emit('start')"
        >
          <Play />
        </MIconButton>
      </MTooltip>
      <MTooltip :text="stopHint" placement="bottom">
        <MIconButton label="Stop" :disabled="!canStop" data-test="tb-stop" @click="$emit('stop')">
          <Square />
        </MIconButton>
      </MTooltip>
      <span class="toolbar__sep" aria-hidden="true" />
      <MTooltip :text="settingsHint" placement="bottom">
        <MIconButton
          label="Settings"
          :disabled="!canEditSettings"
          data-test="tb-settings"
          @click="$emit('settings')"
        >
          <SlidersHorizontal />
        </MIconButton>
      </MTooltip>
    </div>
    <MMenu
      :open="importOpen"
      :items="importItems"
      :x="menuPos.x"
      :y="menuPos.y"
      aria-label="Import"
      @select="onImport"
      @close="importOpen = false"
    />
  </header>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { PackageOpen, Play, Plus, SlidersHorizontal, Square } from 'lucide-vue-next'
import MIconButton from '../ui/MIconButton.vue'
import MMenu, { type MenuItem } from '../ui/MMenu.vue'
import MTooltip from '../ui/MTooltip.vue'

/**
 * The main pane's top row. It is a window drag region (the title bar is an overlay); buttons stay
 * clickable because Tauri only drags from elements that carry `data-tauri-drag-region` themselves.
 */
export default defineComponent({
  name: 'AppToolbar',
  components: { MIconButton, MMenu, MTooltip, PackageOpen, Play, Plus, SlidersHorizontal, Square },
  props: {
    title: { type: String, default: '' },
    canStart: { type: Boolean, default: false },
    canStop: { type: Boolean, default: false },
    canEditSettings: { type: Boolean, default: false },
    /** Why Settings is unavailable (shown as its tooltip when disabled). */
    settingsDisabledReason: { type: String, default: 'Select a VM first' },
  },
  emits: ['new-vm', 'import-archive', 'add-existing', 'start', 'stop', 'settings'],
  data() {
    return {
      importOpen: false,
      menuPos: { x: 0, y: 0 },
      importItems: [
        { id: 'archive', label: 'Import Exported VM…' },
        { id: 'existing', label: 'Add Existing VM…' },
      ] as MenuItem[],
    }
  },
  computed: {
    startHint(): string {
      return this.canStart ? 'Start' : 'Start (select a stopped VM)'
    },
    stopHint(): string {
      return this.canStop ? 'Shut down' : 'Shut down (select a running VM)'
    },
    settingsHint(): string {
      return this.canEditSettings ? 'VM settings' : `Settings (${this.settingsDisabledReason})`
    },
  },
  methods: {
    openImport(event: MouseEvent) {
      const el = (event.currentTarget as HTMLElement | null)?.getBoundingClientRect()
      this.menuPos = { x: el?.left ?? 0, y: el ? el.bottom + 4 : 0 }
      this.importOpen = true
    },
    onImport(id: string) {
      this.importOpen = false
      if (id === 'archive') this.$emit('import-archive')
      else if (id === 'existing') this.$emit('add-existing')
    },
  },
})
</script>

<style scoped>
.toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-4);
  height: var(--toolbar-height, 52px);
  padding: 0 var(--space-4);
  border-bottom: 1px solid var(--border);
  background: var(--surface);
  user-select: none;
  -webkit-user-select: none;
}
.toolbar__lead {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  min-width: 0;
  flex: 1;
  height: 100%;
}
.toolbar__title {
  margin: 0;
  font-size: var(--text-md);
  font-weight: var(--weight-semibold);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.toolbar__actions {
  display: flex;
  align-items: center;
  gap: var(--space-1);
}
.toolbar__sep {
  width: 1px;
  height: 18px;
  margin: 0 var(--space-1);
  background: var(--border);
}
</style>
