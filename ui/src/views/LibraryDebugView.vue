<template>
  <section class="library">
    <header class="head">
      <div>
        <h1>Library</h1>
        <p class="muted">
          Preview page: every VM bundle in your library, with debug run controls. The real VM list
          arrives in M3.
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

    <div class="card">
      <CreateVmForm />
    </div>

    <SerialPanel
      v-if="serialVm"
      :vm-id="serialVm.id"
      :title="serialVm.name"
      data-test="serial-panel"
      @close="serialFor = null"
    />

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
            <th>State</th>
            <th />
          </tr>
        </thead>
        <tbody>
          <template v-for="vm in vms" :key="vm.path">
            <tr
              v-if="vm.config && editing && editing.id === vm.config.id"
              class="editing"
              :data-test="`edit-${vm.config.name}`"
            >
              <td class="name">
                <input
                  v-model="editing.name"
                  type="text"
                  class="name-input"
                  data-test="edit-name"
                />
              </td>
              <td>
                <span class="arch" :class="vm.config.arch">{{ archLabel(vm.config.arch) }}</span>
              </td>
              <td>{{ osLabel(vm.config.os) }}</td>
              <td class="num">
                <input
                  v-model.number="editing.cores"
                  type="number"
                  min="1"
                  class="num-input"
                  data-test="edit-cores"
                />
              </td>
              <td class="num">
                <input
                  v-model.number="editing.memoryMib"
                  type="number"
                  min="64"
                  step="256"
                  class="num-input wide"
                  data-test="edit-memory"
                />
                MB
              </td>
              <td class="num">{{ diskLabel(vm.config.id) }}</td>
              <td />
              <td class="actions">
                <button class="btn small primary" :disabled="busy" data-test="save" @click="save">
                  Save
                </button>
                <button class="btn small" data-test="cancel" @click="editing = null">Cancel</button>
              </td>
            </tr>
            <tr v-else-if="vm.config" :data-test="`vm-${vm.config.name}`">
              <td class="name">{{ vm.config.name }}</td>
              <td>
                <span class="arch" :class="vm.config.arch">{{ archLabel(vm.config.arch) }}</span>
              </td>
              <td>{{ osLabel(vm.config.os) }}</td>
              <td class="num">{{ vm.config.system.cores }}</td>
              <td class="num">{{ formatMib(vm.config.system.memory_mib) }}</td>
              <td class="num">{{ diskLabel(vm.config.id) }}</td>
              <td class="state-cell">
                <span
                  class="badge"
                  :class="runState(vm.config.id)"
                  :data-test="`state-${vm.config.name}`"
                  >{{ stateLabel(runState(vm.config.id)) }}</span
                >
                <span
                  v-if="accelOf(vm.config.id)"
                  class="accel muted"
                  :title="accelOf(vm.config.id)?.reason"
                  data-test="accel"
                  >{{ accelLabel(vm.config.id) }}</span
                >
              </td>
              <td class="actions">
                <template v-if="!active(vm.config.id)">
                  <button
                    class="btn small primary"
                    :disabled="pending[vm.config.id]"
                    data-test="start"
                    @click="act(vm.config.id, () => start(vm.config!.id))"
                  >
                    Start
                  </button>
                  <button class="btn small" data-test="attach-iso" @click="chooseIso(vm.config)">
                    Attach ISO…
                  </button>
                </template>
                <template v-else>
                  <button
                    v-if="runState(vm.config.id) === 'running'"
                    class="btn small"
                    :disabled="pending[vm.config.id]"
                    data-test="pause"
                    @click="act(vm.config.id, () => pause(vm.config!.id))"
                  >
                    Pause
                  </button>
                  <button
                    v-if="runState(vm.config.id) === 'paused'"
                    class="btn small"
                    :disabled="pending[vm.config.id]"
                    data-test="resume"
                    @click="act(vm.config.id, () => resume(vm.config!.id))"
                  >
                    Resume
                  </button>
                  <button
                    v-if="runState(vm.config.id) === 'running'"
                    class="btn small"
                    :disabled="pending[vm.config.id]"
                    data-test="shutdown"
                    @click="shutDownVm(vm.config)"
                  >
                    Shut down
                  </button>
                  <button
                    class="btn small"
                    :class="{ danger: offerForce[vm.config.id] }"
                    data-test="force-stop"
                    @click="act(vm.config.id, () => forceStop(vm.config!.id))"
                  >
                    Force stop
                  </button>
                </template>
                <button
                  class="btn small"
                  :disabled="active(vm.config.id)"
                  data-test="edit"
                  @click="startEdit(vm.config)"
                >
                  Edit
                </button>
                <button
                  class="btn small"
                  :disabled="isImporting(vm.config.id) || active(vm.config.id)"
                  data-test="import"
                  @click="chooseAndImport(vm.config)"
                >
                  Import disk…
                </button>
                <button
                  class="btn small"
                  :class="{ primary: serialFor === vm.config.id }"
                  data-test="serial"
                  @click="toggleSerial(vm.config.id)"
                >
                  Serial
                </button>
                <button class="btn small" data-test="reveal" @click="reveal(vm.config.id)">
                  Show in Finder
                </button>
                <button
                  v-if="confirmDelete === vm.config.id"
                  class="btn small danger"
                  :disabled="busy"
                  data-test="confirm-delete"
                  @click="destroy(vm.config.id)"
                >
                  Move to Trash?
                </button>
                <button
                  v-else
                  class="btn small"
                  :disabled="active(vm.config.id)"
                  data-test="delete"
                  @click="confirmDelete = vm.config.id"
                >
                  Delete
                </button>
              </td>
            </tr>
            <tr
              v-if="vm.config && crashOf(vm.config.id)"
              class="crash-row"
              :data-test="`crash-${vm.config.name}`"
            >
              <td colspan="8">
                <p class="crash-title">{{ crashOf(vm.config.id)?.summary }}</p>
                <pre v-if="crashOf(vm.config.id)?.lines.length" class="crash-log">{{
                  crashOf(vm.config.id)?.lines.join('\n')
                }}</pre>
                <p v-else class="muted">The QEMU log was empty.</p>
              </td>
            </tr>
            <tr
              v-if="vm.config && importOp(vm.config.id)"
              class="op-row"
              :data-test="`import-${vm.config.name}`"
            >
              <td colspan="8">
                <div class="op">
                  <span class="op-label">{{ importOp(vm.config.id)?.label }}</span>
                  <ProgressBar
                    :percent="importOp(vm.config.id)?.percent ?? 0"
                    :label="importOp(vm.config.id)?.label"
                  />
                  <span class="num">{{ Math.floor(importOp(vm.config.id)?.percent ?? 0) }} %</span>
                </div>
              </td>
            </tr>
            <tr v-else-if="!vm.config" class="broken" data-test="broken">
              <td class="name">{{ vm.folder_name }}</td>
              <td colspan="7" class="warn-text">Can't be read: {{ vm.error }}</td>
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
import { open } from '@tauri-apps/plugin-dialog'
import { useLibraryStore, type VmConfig } from '../stores/library'
import { newOpId, useOpsStore, type Op } from '../stores/ops'
import { isActive, useRunnerStore, type RunState } from '../stores/runner'
import type { DriveInterface } from '../bindings'
import CreateVmForm from '../components/CreateVmForm.vue'
import ProgressBar from '../components/ProgressBar.vue'
import SerialPanel from '../components/SerialPanel.vue'

/** File types offered by "Import disk…". */
const DISK_FILTERS = [
  { name: 'Disk images', extensions: ['qcow2', 'img', 'raw', 'vmdk', 'vdi', 'vhd', 'vhdx'] },
  { name: 'All files', extensions: ['*'] },
]
/** File types offered by "Attach ISO…". */
const ISO_FILTERS = [
  { name: 'Disc images', extensions: ['iso', 'img'] },
  { name: 'All files', extensions: ['*'] },
]
const STATE_LABELS: Record<RunState, string> = {
  stopped: 'Stopped',
  starting: 'Starting',
  running: 'Running',
  paused: 'Paused',
  stopping: 'Stopping',
  crashed: 'Crashed',
}
import { toApiError } from '../api'
import { archLabel, formatBytes, formatMib, osLabel } from '../format'

export default defineComponent({
  name: 'LibraryDebugView',
  components: { CreateVmForm, ProgressBar, SerialPanel },
  data() {
    return {
      actionError: null as string | null,
      busy: false,
      /** The row being edited, with its unsaved values. */
      editing: null as { id: string; name: string; cores: number; memoryMib: number } | null,
      /** Id of the VM whose Delete button was pressed once. */
      confirmDelete: null as string | null,
      /** Running import operation id per VM id. */
      imports: {} as Record<string, string>,
      /** VM ids with a run command in flight. */
      pending: {} as Record<string, boolean>,
      /** The VM whose serial console is shown. */
      serialFor: null as string | null,
      /** VM ids whose guest ignored "Shut down": Force stop is highlighted. */
      offerForce: {} as Record<string, boolean>,
    }
  },
  computed: {
    ...mapState(useLibraryStore, ['vms', 'loading', 'error', 'diskBytes']),
    ...mapState(useOpsStore, ['ops']),
    ...mapState(useRunnerStore, ['runOf']),
    serialVm(): { id: string; name: string } | null {
      const config = this.vms.find((v) => v.config?.id === this.serialFor)?.config
      return config ? { id: config.id, name: config.name } : null
    },
  },
  mounted() {
    void this.refresh()
  },
  methods: {
    ...mapActions(useLibraryStore, [
      'refresh',
      'showInFinder',
      'update',
      'rename',
      'remove',
      'importDisk',
    ]),
    ...mapActions(useLibraryStore, ['attachIso']),
    ...mapActions(useOpsStore, { removeOp: 'remove' }),
    ...mapActions(useRunnerStore, ['start', 'pause', 'resume', 'shutDown', 'forceStop']),
    runState(id: string): RunState {
      return this.runOf(id).state.state
    },
    active(id: string): boolean {
      return isActive(this.runState(id))
    },
    /** Why the VM crashed, while its state is Crashed. */
    crashOf(id: string): { summary: string; lines: string[] } | null {
      const state = this.runOf(id).state
      if (state.state !== 'crashed') return null
      const summary =
        state.code === null || state.code === undefined
          ? 'QEMU was killed (by a signal, e.g. from Activity Monitor). Last lines of its log:'
          : `QEMU stopped with exit code ${state.code}. Last lines of its log:`
      return { summary, lines: state.last_log_lines }
    },
    stateLabel(state: RunState): string {
      return STATE_LABELS[state]
    },
    accelOf(id: string) {
      return this.runOf(id).accel
    },
    accelLabel(id: string): string {
      const a = this.accelOf(id)
      if (!a) return ''
      return `${a.native ? 'Native' : 'Emulated'} · ${a.accel.toUpperCase()}`
    },
    /** Runs a lifecycle command for VM `id`, one at a time per VM. */
    async act(id: string, action: () => Promise<unknown>): Promise<boolean> {
      this.pending[id] = true
      this.offerForce[id] = false
      try {
        return await this.run(action)
      } finally {
        delete this.pending[id]
      }
    },
    async shutDownVm(config: VmConfig) {
      let outcome: string | null = null
      await this.act(config.id, async () => {
        outcome = await this.shutDown(config.id)
      })
      if (outcome === 'timed_out') {
        this.offerForce[config.id] = true
        this.actionError = `"${config.name}" did not power off in time. Use Force stop to turn it off.`
      }
    },
    toggleSerial(id: string) {
      this.serialFor = this.serialFor === id ? null : id
    },
    /** Asks for an ISO and puts it in the VM's CD drive. */
    async chooseIso(config: VmConfig) {
      const iso = await open({ multiple: false, directory: false, filters: ISO_FILTERS })
      if (typeof iso !== 'string') return
      await this.run(() => this.attachIso(config, iso))
    },
    importOp(id: string): Op | undefined {
      const opId = this.imports[id]
      return opId ? this.ops[opId] : undefined
    },
    isImporting(id: string): boolean {
      return this.importOp(id)?.state === 'running'
    },
    /** Asks for an image file and imports it as a new disk of `config`. */
    async chooseAndImport(config: VmConfig) {
      const source = await open({ multiple: false, directory: false, filters: DISK_FILTERS })
      if (typeof source !== 'string') return
      // Same interface as the VM's first disk, else virtio.
      const iface: DriveInterface =
        config.drives.find((d) => d.kind === 'disk')?.interface ?? 'virtio'
      const opId = newOpId()
      this.imports[config.id] = opId
      // A failure is reported above the table by run().
      await this.run(() => this.importDisk(config.id, source, iface, opId))
      delete this.imports[config.id]
      this.removeOp(opId)
    },
    archLabel,
    formatMib,
    osLabel,
    diskLabel(id: string): string {
      const bytes = this.diskBytes(id)
      return bytes === null ? '—' : formatBytes(bytes)
    },
    /** Runs a backend action, showing its error above the table. Returns true on success. */
    async run(action: () => Promise<unknown>): Promise<boolean> {
      this.actionError = null
      this.busy = true
      try {
        await action()
        return true
      } catch (error) {
        this.actionError = toApiError(error).message
        return false
      } finally {
        this.busy = false
      }
    },
    startEdit(config: VmConfig) {
      this.confirmDelete = null
      this.editing = {
        id: config.id,
        name: config.name,
        cores: config.system.cores,
        memoryMib: config.system.memory_mib,
      }
    },
    /** Saves cores and memory, then renames if the name changed. */
    async save() {
      const edit = this.editing
      const vm = this.vms.find((v) => v.config?.id === edit?.id)
      if (!edit || !vm?.config) return
      const config = vm.config
      const ok = await this.run(async () => {
        if (config.system.cores !== edit.cores || config.system.memory_mib !== edit.memoryMib) {
          await this.update({
            ...config,
            system: { ...config.system, cores: edit.cores, memory_mib: edit.memoryMib },
          })
        }
        if (edit.name.trim() && edit.name.trim() !== config.name) {
          await this.rename(edit.id, edit.name.trim())
        }
      })
      if (ok) this.editing = null
    },
    async destroy(id: string) {
      await this.run(() => this.remove(id))
      this.confirmDelete = null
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
.btn + .btn {
  margin-left: 6px;
}
.btn.primary {
  background: var(--text);
  color: var(--bg);
  border-color: var(--text);
}
.btn.danger {
  border-color: var(--danger);
  color: var(--danger);
}
.op-row td {
  background: var(--bg);
}
.op {
  display: flex;
  align-items: center;
  gap: 12px;
  font-size: 12px;
}
.op-label {
  color: var(--muted);
  max-width: 280px;
  overflow: hidden;
  text-overflow: ellipsis;
}
.editing td {
  background: var(--bg);
}
.name-input,
.num-input {
  font: inherit;
  font-size: 13px;
  padding: 3px 6px;
  border-radius: 6px;
  border: 1px solid var(--border);
  background: var(--surface);
  color: var(--text);
}
.num-input {
  width: 56px;
  text-align: right;
}
.num-input.wide {
  width: 80px;
}
.badge {
  display: inline-block;
  padding: 1px 8px;
  border-radius: 999px;
  font-size: 12px;
  border: 1px solid var(--border);
  color: var(--muted);
}
.badge.running {
  color: var(--ok);
  border-color: currentColor;
}
.badge.paused,
.badge.starting,
.badge.stopping {
  color: var(--warn);
  border-color: currentColor;
}
.badge.crashed {
  color: var(--danger);
  border-color: currentColor;
}
.accel {
  margin-left: 8px;
  font-size: 12px;
}
.crash-row td {
  background: var(--bg);
  white-space: normal;
}
.crash-title {
  margin: 0 0 6px;
  color: var(--danger);
  font-weight: 600;
}
.crash-log {
  margin: 0;
  max-height: 220px;
  overflow: auto;
  font-family: ui-monospace, 'SF Mono', Menlo, Consolas, monospace;
  font-size: 12px;
  white-space: pre-wrap;
  word-break: break-all;
}
.btn:disabled {
  opacity: 0.6;
  cursor: default;
}
</style>
