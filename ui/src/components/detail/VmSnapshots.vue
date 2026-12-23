<template>
  <MCard title="Snapshots" class="snapshots" data-test="snapshots">
    <template #actions>
      <MButton
        size="sm"
        variant="primary"
        :disabled="!canTake"
        :loading="busy === 'taking'"
        data-test="snapshot-take"
        @click="openTake"
      >
        <template #icon><CameraIcon /></template>
        Take Snapshot…
      </MButton>
    </template>

    <div
      v-if="eligibility && !eligibility.allowed"
      class="snapshots__off"
      data-test="snapshot-reasons"
    >
      <p class="snapshots__off-title">Snapshots are off for this VM</p>
      <ul>
        <li v-for="r in eligibility.reasons" :key="r">{{ r }}</li>
      </ul>
    </div>
    <p v-else-if="error" class="snapshots__error" data-test="snapshot-error">
      {{ error.message }}
    </p>
    <template v-else>
      <p
        v-for="w in eligibility?.warnings ?? []"
        :key="w"
        class="snapshots__hint"
        data-test="snapshot-warning"
      >
        {{ w }}
      </p>
      <p v-if="busy === 'loading' && !list.length" class="snapshots__hint">Loading…</p>
      <p v-else-if="!list.length" class="snapshots__empty" data-test="snapshot-empty">
        No snapshots yet. A snapshot saves the disks{{ running ? ' and memory' : '' }} as they are
        now, so you can come back to this moment.
      </p>
      <ol v-else class="snapshots__timeline" data-test="snapshot-list">
        <li
          v-for="s in newestFirst"
          :key="s.name"
          class="snapshots__item"
          :data-test="`snapshot-${s.name}`"
        >
          <span class="snapshots__dot" :class="{ 'snapshots__dot--state': s.has_state }" />
          <div class="snapshots__text">
            <span class="snapshots__name">{{ s.name }}</span>
            <span class="snapshots__meta">{{ date(s) }} · {{ contents(s) }}</span>
          </div>
          <div class="snapshots__actions">
            <MButton
              size="sm"
              :disabled="!!busy || !!blocked(s) || transitional"
              :title="blocked(s)"
              :data-test="`snapshot-restore-${s.name}`"
              @click="confirming = { action: 'restore', name: s.name }"
            >
              <template #icon><RotateCcw /></template>
              Restore
            </MButton>
            <MIconButton
              :label="`Delete ${s.name}`"
              size="sm"
              :disabled="!!busy || transitional"
              :data-test="`snapshot-delete-${s.name}`"
              @click="confirming = { action: 'delete', name: s.name }"
            >
              <Trash2 />
            </MIconButton>
          </div>
        </li>
      </ol>
    </template>

    <MDialog v-model:open="taking" title="Take a snapshot" size="sm">
      <form id="snapshot-form" @submit.prevent="take">
        <MTextInput
          v-model="newName"
          label="Name"
          :maxlength="64"
          :error="nameError"
          :hint="takeHint"
          data-test="snapshot-name"
        />
      </form>
      <template #footer>
        <MButton @click="taking = false">Cancel</MButton>
        <MButton
          variant="primary"
          type="submit"
          form="snapshot-form"
          :disabled="!!nameError"
          data-test="snapshot-take-confirm"
        >
          Take Snapshot
        </MButton>
      </template>
    </MDialog>
    <MConfirmDialog
      :open="confirming !== null"
      :title="confirmTitle"
      :message="confirmMessage"
      :confirm-label="confirming?.action === 'delete' ? 'Delete' : 'Restore'"
      :danger="confirming?.action === 'delete'"
      @confirm="onConfirm"
      @cancel="confirming = null"
    />
  </MCard>
</template>

<script lang="ts">
import { defineComponent, type PropType } from 'vue'
import { mapActions, mapState } from 'pinia'
import { Camera as CameraIcon, RotateCcw, Trash2 } from 'lucide-vue-next'
import type { ApiError } from '../../api'
import { attempt } from '../../notify'
import {
  useSnapshotsStore,
  type SnapshotBusy,
  type SnapshotEligibility,
  type VmSnapshot,
} from '../../stores/snapshots'
import { useToastsStore } from '../../stores/toasts'
import type { RunState } from '../../stores/vms'
import MButton from '../ui/MButton.vue'
import MCard from '../ui/MCard.vue'
import MConfirmDialog from '../ui/MConfirmDialog.vue'
import MDialog from '../ui/MDialog.vue'
import MIconButton from '../ui/MIconButton.vue'
import MTextInput from '../ui/MTextInput.vue'
import {
  defaultSnapshotName,
  restoreBlocked,
  snapshotContents,
  snapshotDate,
  snapshotNameError,
} from './snapshots'

/** The VM's snapshots, newest first, with Take, Restore and Delete. */
export default defineComponent({
  name: 'VmSnapshots',
  components: {
    CameraIcon,
    MButton,
    MCard,
    MConfirmDialog,
    MDialog,
    MIconButton,
    MTextInput,
    RotateCcw,
    Trash2,
  },
  props: {
    vmId: { type: String, required: true },
    vmName: { type: String, required: true },
    state: { type: String as PropType<RunState>, required: true },
  },
  data() {
    return {
      taking: false,
      newName: '',
      confirming: null as { action: 'restore' | 'delete'; name: string } | null,
    }
  },
  computed: {
    ...mapState(useSnapshotsStore, ['listOf', 'busyOf']),
    list(): VmSnapshot[] {
      return this.listOf(this.vmId)
    },
    newestFirst(): VmSnapshot[] {
      return [...this.list].reverse()
    },
    eligibility(): SnapshotEligibility | null {
      return useSnapshotsStore().eligibility[this.vmId] ?? null
    },
    error(): ApiError | null {
      return useSnapshotsStore().errors[this.vmId] ?? null
    },
    busy(): SnapshotBusy {
      return this.busyOf(this.vmId)
    },
    running(): boolean {
      return this.state === 'running' || this.state === 'paused'
    },
    /** Starting or stopping: QEMU is neither usable nor gone. */
    transitional(): boolean {
      return this.state === 'starting' || this.state === 'stopping'
    },
    canTake(): boolean {
      return !!this.eligibility?.allowed && !this.busy && !this.transitional && !this.error
    },
    nameError(): string {
      return snapshotNameError(
        this.newName,
        this.list.map((s) => s.name),
      )
    },
    takeHint(): string {
      return this.running
        ? 'The VM pauses for a moment while its memory is saved.'
        : 'The VM is stopped: the snapshot keeps its disks.'
    },
    confirmTitle(): string {
      const c = this.confirming
      if (!c) return ''
      return c.action === 'delete' ? `Delete “${c.name}”?` : `Restore “${c.name}”?`
    },
    confirmMessage(): string {
      const c = this.confirming
      if (!c) return ''
      if (c.action === 'delete')
        return 'The snapshot is removed for good. The VM itself is not changed.'
      const s = this.list.find((x) => x.name === c.name)
      if (this.running)
        return `${this.vmName} jumps back to this moment. Everything since is lost, unless you take a snapshot first.`
      return s?.has_state
        ? 'The disks go back to this moment, and the next start resumes where the VM was. Changes since are lost.'
        : 'The disks go back to this moment. Changes since are lost.'
    },
  },
  watch: {
    vmId() {
      void this.load(this.vmId)
    },
    /** The list comes from QEMU while the VM runs and from its images while it is stopped. */
    state(now: RunState, before: RunState) {
      const settled = (s: RunState) => s === 'running' || s === 'stopped' || s === 'crashed'
      if (settled(now) && now !== before && !(now === 'running' && before === 'paused')) {
        void this.load(this.vmId)
      }
    },
  },
  mounted() {
    void this.load(this.vmId)
  },
  methods: {
    ...mapActions(useSnapshotsStore, ['load']),
    date: snapshotDate,
    contents: snapshotContents,
    blocked(s: VmSnapshot): string {
      return restoreBlocked(s, this.running)
    },
    openTake() {
      this.newName = defaultSnapshotName()
      this.taking = true
    },
    async take() {
      if (this.nameError) return
      const name = this.newName.trim()
      this.taking = false
      const done = await attempt(`Could not take a snapshot of ${this.vmName}`, async () => {
        await useSnapshotsStore().take(this.vmId, name)
        return true
      })
      if (done)
        useToastsStore().push({
          kind: 'success',
          title: `Snapshot “${name}” taken`,
          message: this.vmName,
        })
    },
    async onConfirm() {
      const c = this.confirming
      this.confirming = null
      if (!c) return
      const store = useSnapshotsStore()
      if (c.action === 'delete') {
        await attempt(`Could not delete “${c.name}”`, () => store.remove(this.vmId, c.name))
        return
      }
      const done = await attempt(`Could not restore “${c.name}”`, async () => {
        await store.restore(this.vmId, c.name)
        return true
      })
      if (done)
        useToastsStore().push({
          kind: 'success',
          title: `Restored “${c.name}”`,
          message: this.vmName,
        })
    },
  },
})
</script>

<style scoped>
.snapshots__off {
  padding: var(--space-2) var(--space-3);
  border-radius: var(--radius-sm);
  background: var(--sand);
  color: var(--on-sand);
  font-size: var(--text-sm);
}
.snapshots__off-title {
  margin: 0 0 var(--space-1);
  font-weight: 600;
}
.snapshots__off ul {
  margin: 0;
  padding-left: var(--space-4);
}
.snapshots__error {
  margin: 0;
  color: var(--danger);
  font-size: var(--text-sm);
}
.snapshots__hint,
.snapshots__empty {
  margin: 0 0 var(--space-2);
  color: var(--text-muted);
  font-size: var(--text-sm);
}
.snapshots__timeline {
  position: relative;
  margin: 0;
  padding: 0;
  list-style: none;
}
/* The line the dots sit on. */
.snapshots__timeline::before {
  position: absolute;
  top: 10px;
  bottom: 10px;
  left: 5px;
  width: 2px;
  background: var(--border);
  content: '';
}
.snapshots__item {
  position: relative;
  display: grid;
  grid-template-columns: 12px minmax(0, 1fr) auto;
  align-items: center;
  gap: var(--space-3);
  padding: var(--space-2) 0;
}
.snapshots__dot {
  width: 12px;
  height: 12px;
  border: 2px solid var(--border-strong);
  border-radius: 50%;
  background: var(--surface);
}
.snapshots__dot--state {
  border-color: var(--accent);
  background: var(--accent);
}
.snapshots__text {
  display: flex;
  min-width: 0;
  flex-direction: column;
}
.snapshots__name {
  overflow: hidden;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.snapshots__meta {
  color: var(--text-muted);
  font-size: var(--text-xs);
}
.snapshots__actions {
  display: flex;
  align-items: center;
  gap: var(--space-1);
}
</style>
