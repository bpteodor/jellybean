<template>
  <div class="vm-list-wrap">
    <div class="vm-list__tools">
      <label class="vm-list__search">
        <SearchIcon class="vm-list__search-icon" aria-hidden="true" />
        <input
          :value="vmQuery"
          type="search"
          placeholder="Search"
          aria-label="Search VMs by name, OS or architecture"
          data-test="vm-search"
          @input="setVmQuery(($event.target as HTMLInputElement).value)"
          @keydown.esc="setVmQuery('')"
        />
      </label>
      <MIconButton
        size="sm"
        :label="`Sort by ${sortLabels[vmSort]}`"
        data-test="vm-sort"
        @click="openSortMenu"
      >
        <ArrowDownUp />
      </MIconButton>
    </div>
    <MMenu
      :open="sortMenu.open"
      :x="sortMenu.x"
      :y="sortMenu.y"
      :items="sortItems"
      aria-label="Sort VMs"
      @select="setVmSort($event as VmSort)"
      @close="sortMenu.open = false"
    />
    <div class="vm-list" role="listbox" aria-label="Virtual machines" data-test="vm-list">
      <p v-if="!loaded" class="vm-list__note">Loading…</p>
      <p v-else-if="allRows.length === 0" class="vm-list__note">No VMs yet</p>
      <p v-else-if="rows.length === 0" class="vm-list__note" data-test="vm-no-match">
        No VMs match “{{ vmQuery }}”
      </p>
      <VmListItem
        v-for="row in rows"
        :key="row.key"
        :name="row.name"
        :arch="row.arch"
        :os="row.os"
        :icon="row.icon"
        :state="row.state"
        :error="row.error"
        :selected="row.id !== null && row.id === selectedId"
        :data-test="`vm-item-${row.key}`"
        @click="select(row)"
      />
    </div>
  </div>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapActions, mapState } from 'pinia'
import { ArrowDownUp, Search as SearchIcon } from 'lucide-vue-next'
import { useLayoutStore } from '../../stores/layout'
import { useLibraryStore } from '../../stores/library'
import { useRunnerStore } from '../../stores/runner'
import MIconButton from '../ui/MIconButton.vue'
import MMenu, { type MenuItem } from '../ui/MMenu.vue'
import VmListItem from './VmListItem.vue'
import { SORT_LABELS, filterAndSort, type VmRow, type VmSort } from './vmListModel'

/** The sidebar's VM list with search and sort. The selected VM is the one in the route (`/vm/:id`). */
export default defineComponent({
  name: 'VmSidebarList',
  components: { ArrowDownUp, MIconButton, MMenu, SearchIcon, VmListItem },
  data() {
    return {
      sortLabels: SORT_LABELS,
      sortMenu: { open: false, x: 0, y: 0 },
    }
  },
  computed: {
    ...mapState(useLibraryStore, ['vms', 'loaded']),
    ...mapState(useRunnerStore, ['runOf']),
    ...mapState(useLayoutStore, ['vmSort', 'vmQuery']),
    selectedId(): string | null {
      const id = this.$route.params.id
      return typeof id === 'string' ? id : null
    },
    allRows(): VmRow[] {
      return this.vms.map((entry): VmRow => {
        const c = entry.config
        if (!c) {
          return {
            key: entry.path,
            id: null,
            name: entry.folder_name,
            arch: 'x86_64',
            os: 'other',
            icon: null,
            state: 'stopped',
            error: entry.error ?? 'This VM could not be read.',
            lastUsed: null,
          }
        }
        return {
          key: c.id,
          id: c.id,
          name: c.name,
          arch: c.arch,
          os: c.os,
          icon: c.icon,
          state: this.runOf(c.id).state.state,
          error: null,
          lastUsed: entry.last_used,
        }
      })
    },
    rows(): VmRow[] {
      return filterAndSort(this.allRows, this.vmQuery, this.vmSort)
    },
    sortItems(): MenuItem[] {
      return (Object.keys(SORT_LABELS) as VmSort[]).map((id) => ({
        id,
        label: `Sort by ${SORT_LABELS[id]}`,
        checked: id === this.vmSort,
      }))
    },
  },
  methods: {
    ...mapActions(useLayoutStore, ['setVmSort', 'setVmQuery']),
    select(row: VmRow) {
      if (row.id && row.id !== this.selectedId) void this.$router.push(`/vm/${row.id}`)
    },
    openSortMenu(event: MouseEvent) {
      const rect = (event.currentTarget as HTMLElement).getBoundingClientRect()
      this.sortMenu = { open: true, x: rect.left, y: rect.bottom + 4 }
    },
  },
})
</script>

<style scoped>
.vm-list__tools {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  padding: 0 0 var(--space-2);
}
.vm-list__search {
  position: relative;
  display: flex;
  align-items: center;
  flex: 1;
  min-width: 0;
}
.vm-list__search-icon {
  position: absolute;
  left: 8px;
  width: 14px;
  height: 14px;
  color: var(--text-faint);
  pointer-events: none;
}
.vm-list__search input {
  width: 100%;
  height: 28px;
  padding: 0 var(--space-2) 0 28px;
  border: 1px solid transparent;
  border-radius: var(--radius-md);
  background: var(--surface-active);
  color: var(--text);
  font: inherit;
  font-size: var(--text-base);
}
.vm-list__search input::placeholder {
  color: var(--text-faint);
}
.vm-list__search input:focus-visible {
  outline: none;
  border-color: var(--accent);
  box-shadow: var(--focus-ring);
}
.vm-list {
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.vm-list__note {
  margin: var(--space-2) var(--space-3);
  font-size: var(--text-sm);
  color: var(--text-faint);
}
</style>
