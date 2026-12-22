<template>
  <section class="library">
    <header class="head">
      <div>
        <h1>Library</h1>
        <p class="muted">
          Preview page: every VM bundle in your library. The real VM list arrives in M3.
        </p>
      </div>
      <button class="btn" :disabled="loading" data-test="refresh" @click="refresh">
        {{ loading ? 'Loading…' : 'Refresh' }}
      </button>
    </header>

    <p v-if="error" class="card danger" role="alert">{{ error.message }}</p>
    <p v-if="actionError" class="card danger" role="alert" data-test="action-error">
      {{ actionError }}
    </p>

    <div class="card table-card">
      <table v-if="vms.length" class="vms">
        <thead>
          <tr>
            <th>Name</th>
            <th>Architecture</th>
            <th>OS</th>
            <th class="num">Cores</th>
            <th class="num">Memory</th>
            <th class="num">Disk</th>
            <th />
          </tr>
        </thead>
        <tbody>
          <template v-for="vm in vms" :key="vm.path">
            <tr v-if="vm.config" :data-test="`vm-${vm.config.name}`">
              <td class="name">{{ vm.config.name }}</td>
              <td>
                <span class="arch" :class="vm.config.arch">{{ archLabel(vm.config.arch) }}</span>
              </td>
              <td>{{ osLabel(vm.config.os) }}</td>
              <td class="num">{{ vm.config.system.cores }}</td>
              <td class="num">{{ formatMib(vm.config.system.memory_mib) }}</td>
              <td class="num">{{ diskLabel(vm.config.id) }}</td>
              <td class="actions">
                <button class="btn small" data-test="reveal" @click="reveal(vm.config.id)">
                  Show in Finder
                </button>
              </td>
            </tr>
            <tr v-else class="broken" data-test="broken">
              <td class="name">{{ vm.folder_name }}</td>
              <td colspan="6" class="warn-text">Can't be read: {{ vm.error }}</td>
            </tr>
          </template>
        </tbody>
      </table>
      <p v-else-if="!loading" class="muted empty" data-test="empty">No VMs yet.</p>
    </div>
  </section>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapActions, mapState } from 'pinia'
import { useLibraryStore } from '../stores/library'
import { toApiError } from '../api'
import { archLabel, formatBytes, formatMib, osLabel } from '../format'

export default defineComponent({
  name: 'LibraryDebugView',
  data() {
    return { actionError: null as string | null }
  },
  computed: {
    ...mapState(useLibraryStore, ['vms', 'loading', 'error', 'diskBytes']),
  },
  mounted() {
    void this.refresh()
  },
  methods: {
    ...mapActions(useLibraryStore, ['refresh', 'showInFinder']),
    archLabel,
    formatMib,
    osLabel,
    diskLabel(id: string): string {
      const bytes = this.diskBytes(id)
      return bytes === null ? '—' : formatBytes(bytes)
    },
    async run(action: () => Promise<unknown>) {
      this.actionError = null
      try {
        await action()
      } catch (error) {
        this.actionError = toApiError(error).message
      }
    },
    reveal(id: string) {
      return this.run(() => this.showInFinder(id))
    },
  },
})
</script>

<style scoped>
.library {
  max-width: 980px;
  display: flex;
  flex-direction: column;
  gap: 16px;
}
.head {
  display: flex;
  justify-content: space-between;
  align-items: flex-start;
}
h1 {
  margin: 0 0 4px;
}
.muted {
  color: var(--muted);
}
.warn-text {
  color: var(--warn);
}
.card {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  padding: 16px 18px;
  margin: 0;
}
.card.danger {
  border-color: var(--danger);
  color: var(--danger);
}
.table-card {
  padding: 4px 0;
  overflow-x: auto;
}
.empty {
  padding: 12px 18px;
  margin: 0;
}
table {
  width: 100%;
  border-collapse: collapse;
}
th,
td {
  text-align: left;
  padding: 8px 14px;
  border-bottom: 1px solid var(--border);
  white-space: nowrap;
}
tbody tr:last-child td {
  border-bottom: none;
}
th {
  font-size: 12px;
  font-weight: 600;
  color: var(--muted);
}
.num {
  text-align: right;
  font-variant-numeric: tabular-nums;
}
.name {
  font-weight: 600;
}
.actions {
  text-align: right;
}
.arch::before {
  content: '';
  display: inline-block;
  width: 8px;
  height: 8px;
  border-radius: 50%;
  margin-right: 6px;
  vertical-align: middle;
}
.arch.aarch64::before {
  background: var(--accent-arm);
}
.arch.x86_64::before {
  background: var(--accent-x86);
}
.btn {
  font: inherit;
  padding: 6px 14px;
  border-radius: 8px;
  cursor: pointer;
  border: 1px solid var(--border);
  background: var(--surface);
  color: var(--text);
}
.btn.small {
  padding: 3px 10px;
  font-size: 12px;
}
.btn:disabled {
  opacity: 0.6;
  cursor: default;
}
</style>
