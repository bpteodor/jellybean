<template>
  <div class="vm-list" role="listbox" aria-label="Virtual machines" data-test="vm-list">
    <p v-if="!loaded" class="vm-list__note">Loading…</p>
    <p v-else-if="rows.length === 0" class="vm-list__note">No VMs yet</p>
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
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapState } from 'pinia'
import type { Arch, OsKind } from '../../bindings'
import { useLibraryStore } from '../../stores/library'
import { useRunnerStore } from '../../stores/runner'
import type { DotState } from '../ui/MStatusDot.vue'
import VmListItem from './VmListItem.vue'

export interface VmRow {
  key: string
  id: string | null
  name: string
  arch: Arch
  os: OsKind
  icon: string | null
  state: DotState
  error: string | null
}

/** The sidebar's VM list. The selected VM is the one in the route (`/vm/:id`). */
export default defineComponent({
  name: 'VmSidebarList',
  components: { VmListItem },
  computed: {
    ...mapState(useLibraryStore, ['vms', 'loaded']),
    ...mapState(useRunnerStore, ['runOf']),
    selectedId(): string | null {
      const id = this.$route.params.id
      return typeof id === 'string' ? id : null
    },
    rows(): VmRow[] {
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
        }
      })
    },
  },
  methods: {
    select(row: VmRow) {
      if (row.id && row.id !== this.selectedId) void this.$router.push(`/vm/${row.id}`)
    },
  },
})
</script>

<style scoped>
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
