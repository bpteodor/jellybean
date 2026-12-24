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
      <template v-for="group in vmGroups" :key="group[0]!.id">
        <span class="toolbar__sep" aria-hidden="true" />
        <MTooltip v-for="item in group" :key="item.id" :text="hint(item)" placement="bottom">
          <MIconButton
            :label="hint(item)"
            :class="{ toolbar__danger: item.danger }"
            :data-test="`tb-${item.id}`"
            @click="$emit('vm-action', item.id)"
          >
            <component :is="icons[item.id as VmAction]" />
          </MIconButton>
        </MTooltip>
      </template>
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
import { defineComponent, markRaw, type Component, type PropType } from 'vue'
import {
  CircleMinus,
  Copy,
  Disc,
  FolderOpen,
  HardDriveDownload,
  Monitor,
  PackageOpen,
  Pause,
  Play,
  Plus,
  Share,
  SlidersHorizontal,
  Square,
  Trash2,
} from 'lucide-vue-next'
import MIconButton from '../ui/MIconButton.vue'
import MMenu, { type MenuItem } from '../ui/MMenu.vue'
import type { DotState } from '../ui/MStatusDot.vue'
import MTooltip from '../ui/MTooltip.vue'
import { vmMenuItems, type VmAction } from '../sidebar/vmMenu'

/** One icon per VM context-menu action. */
const ICONS: Record<VmAction, Component> = markRaw({
  start: Play,
  stop: Square,
  pause: Pause,
  resume: Play,
  console: Monitor,
  edit: SlidersHorizontal,
  clone: Copy,
  attachIso: Disc,
  importDisk: HardDriveDownload,
  export: Share,
  finder: FolderOpen,
  delete: Trash2,
  forget: CircleMinus,
})

/**
 * The main pane's top row: New VM and Import, then the selected VM's context-menu actions that
 * apply in its current state (the others are hidden), grouped as in the menu. It is a window drag region (the title bar is an overlay); buttons stay
 * clickable because Tauri only drags from elements that carry `data-tauri-drag-region` themselves.
 */
export default defineComponent({
  name: 'AppToolbar',
  components: { MIconButton, MMenu, MTooltip, PackageOpen, Plus },
  props: {
    title: { type: String, default: '' },
    /** The selected VM's state; null when no VM is selected. */
    vmState: { type: String as PropType<DotState | null>, default: null },
    /** The selected VM lives outside the library (removed instead of trashed). */
    vmExternal: { type: Boolean, default: false },
  },
  emits: ['new-vm', 'import-archive', 'add-existing', 'vm-action'],
  data() {
    return {
      icons: ICONS,
      importOpen: false,
      menuPos: { x: 0, y: 0 },
      importItems: [
        { id: 'archive', label: 'Import Exported VM…' },
        { id: 'existing', label: 'Add Existing VM…' },
      ] as MenuItem[],
    }
  },
  computed: {
    /** The enabled menu items, split into the menu's groups (empty groups dropped). */
    vmGroups(): MenuItem[][] {
      if (!this.vmState) return []
      const groups: MenuItem[][] = [[]]
      for (const item of vmMenuItems(this.vmState, this.vmExternal)) {
        if (item.separator) groups.push([])
        else if (!item.disabled) groups[groups.length - 1]!.push(item)
      }
      return groups.filter((g) => g.length > 0)
    },
  },
  methods: {
    hint(item: MenuItem): string {
      return (item.label ?? '').replace('…', '')
    },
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
.toolbar__danger:not(:disabled):hover {
  color: var(--danger);
}
.toolbar__sep {
  width: 1px;
  height: 18px;
  margin: 0 var(--space-1);
  background: var(--border);
}
</style>
