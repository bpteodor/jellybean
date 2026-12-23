<template>
  <section class="vm-detail" data-test="vm-detail">
    <MEmptyState
      v-if="loaded && !entry"
      compact
      title="VM not found"
      description="It may have been deleted or moved."
    />
    <template v-else-if="config">
      <VmHero
        :name="config.name"
        :arch="config.arch"
        :os="config.os"
        :icon="config.icon"
        :state="state"
        :detail="speedDetail"
        :busy="busy"
        :force-stop-suggested="shutdownTimedOut"
        :thumb="thumbs[config.id] ?? null"
        @start="act('start')"
        @stop="act('stop')"
        @pause="act('pause')"
        @resume="act('resume')"
        @reset="confirming = 'reset'"
        @force-stop="confirming = 'force-stop'"
        @settings="openSettings(config.id)"
        @console="openConsole(config.id)"
      />
      <VmCrashPanel
        v-if="crash"
        :name="config.name"
        :code="crash.code"
        :lines="crash.last_log_lines"
        @open-log="openFullLog"
      />
      <MTabs v-model="tab" :tabs="tabs" aria-label="VM sections">
        <template #overview>
          <div class="vm-detail__overview">
            <VmSpecGrid
              :config="config"
              :drives="drives[id] ?? null"
              :cds="cdDrivesOf(id)"
              :speed="speed"
            />
            <VmLiveStats
              v-if="state === 'running' || state === 'paused'"
              :vm-id="id"
              :cores="config.system.cores"
              :memory-mib="config.system.memory_mib"
            />
            <VmNotes :vm-id="id" :notes="config.notes" :save="saveNotes" />
          </div>
        </template>
        <template #snapshots>
          <VmSnapshots :vm-id="id" :vm-name="config.name" :state="state" />
        </template>
        <template #serial>
          <SerialPanel :vm-id="id" :closable="false" height="420px" />
        </template>
      </MTabs>
    </template>
    <MConfirmDialog
      :open="confirming !== null"
      :title="confirmTitle"
      :message="confirmMessage"
      :confirm-label="confirming === 'reset' ? 'Reset' : 'Force Stop'"
      danger
      @confirm="onConfirm"
      @cancel="confirming = null"
    />
  </section>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapActions, mapState } from 'pinia'
import { useLayoutStore } from '../stores/layout'
import { attempt } from '../notify'
import { runVmAction, type RunAction } from '../vmActions'
import SerialPanel from '../components/SerialPanel.vue'
import VmCrashPanel from '../components/detail/VmCrashPanel.vue'
import VmHero from '../components/detail/VmHero.vue'
import MTabs from '../components/ui/MTabs.vue'
import VmLiveStats from '../components/detail/VmLiveStats.vue'
import VmNotes from '../components/detail/VmNotes.vue'
import VmSnapshots from '../components/detail/VmSnapshots.vue'
import VmSpecGrid from '../components/detail/VmSpecGrid.vue'
import { vmSpeed, type Speed } from '../components/detail/speed'
import MConfirmDialog from '../components/ui/MConfirmDialog.vue'
import MEmptyState from '../components/ui/MEmptyState.vue'
import type { DotState } from '../components/ui/MStatusDot.vue'
import { useVmsStore, type VmConfig, type VmEntry } from '../stores/vms'
import { isStoppedState } from '../vmState'

/** The selected VM's page (route `/vm/:id`). */
export default defineComponent({
  name: 'VmDetailView',
  components: {
    MConfirmDialog,
    MEmptyState,
    MTabs,
    SerialPanel,
    VmCrashPanel,
    VmHero,
    VmLiveStats,
    VmNotes,
    VmSnapshots,
    VmSpecGrid,
  },
  props: {
    id: { type: String, required: true },
  },
  data() {
    return {
      busy: false,
      shutdownTimedOut: false,
      confirming: null as 'reset' | 'force-stop' | null,
      tab: 'overview',
      tabs: [
        { id: 'overview', label: 'Overview' },
        { id: 'snapshots', label: 'Snapshots' },
        { id: 'serial', label: 'Serial' },
      ],
    }
  },
  computed: {
    ...mapState(useVmsStore, [
      'loaded',
      'drives',
      'hostInfo',
      'runOf',
      'entryOf',
      'thumbs',
      'cdDrivesOf',
    ]),
    entry(): VmEntry | undefined {
      return this.entryOf(this.id)
    },
    config(): VmConfig | null {
      return this.entry?.config ?? null
    },
    state(): DotState {
      return this.runOf(this.id).state.state
    },
    crash(): { code: number | null; last_log_lines: string[] } | null {
      const s = this.runOf(this.id).state
      return s.state === 'crashed'
        ? { code: s.code ?? null, last_log_lines: s.last_log_lines }
        : null
    },
    speed(): Speed {
      const c = this.config
      if (!c) return { native: null, label: '', reason: '' }
      const live = isStoppedState(this.state) ? null : this.runOf(this.id).accel
      return vmSpeed(c.arch, c.system.accel_pref, this.hostInfo, live)
    },
    speedDetail(): string {
      const accel = this.runOf(this.id).accel
      if (!accel || this.state === 'stopped' || this.state === 'crashed') return ''
      return `${accel.native ? 'Native' : 'Emulated'} · ${accel.accel.toUpperCase()}`
    },
    confirmTitle(): string {
      const name = this.config?.name ?? 'the VM'
      return this.confirming === 'reset' ? `Reset ${name}?` : `Force stop ${name}?`
    },
    confirmMessage(): string {
      return this.confirming === 'reset'
        ? 'This restarts the VM at once, like pressing a reset button. Unsaved work in the guest is lost.'
        : 'This ends QEMU at once, like pulling the power cord. Unsaved work in the guest is lost.'
    },
  },
  watch: {
    id() {
      this.shutdownTimedOut = false
      this.confirming = null
    },
    state(state: DotState) {
      if (state === 'stopped' || state === 'crashed') this.shutdownTimedOut = false
    },
  },
  mounted() {
    void this.ensureLoaded()
    void this.ensureHost()
  },
  methods: {
    ...mapActions(useVmsStore, ['ensureLoaded', 'ensureHost', 'saveNotes', 'openLog']),
    ...mapActions(useLayoutStore, ['openSettings', 'openConsole']),
    async openFullLog() {
      await attempt('Could not open the log', () => this.openLog(this.id))
    },
    onConfirm() {
      const action = this.confirming
      this.confirming = null
      if (action) void this.act(action === 'force-stop' ? 'forceStop' : action)
    },
    async act(action: RunAction) {
      // A shutdown can take a minute; meanwhile the state shows "Shutting down…".
      this.busy = action !== 'stop'
      if (action === 'start') this.shutdownTimedOut = false
      const outcome = await runVmAction(action, this.id, this.config?.name ?? 'VM')
      if (outcome === 'timed_out') this.shutdownTimedOut = true
      this.busy = false
    },
  },
})
</script>

<style scoped>
.vm-detail__overview {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}
.vm-detail {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
  max-width: 920px;
  margin: 0 auto;
}
</style>
