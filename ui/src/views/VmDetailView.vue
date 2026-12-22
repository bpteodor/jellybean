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
        @start="act('start')"
        @stop="act('stop')"
        @pause="act('pause')"
        @resume="act('resume')"
        @reset="confirming = 'reset'"
        @force-stop="confirming = 'force-stop'"
      />
      <VmCrashPanel
        v-if="crash"
        :name="config.name"
        :code="crash.code"
        :lines="crash.last_log_lines"
        @open-log="openLog"
      />
      <MTabs v-model="tab" :tabs="tabs" aria-label="VM sections">
        <template #overview>
          <div class="vm-detail__overview">
            <VmSpecGrid :config="config" :drives="drives[id] ?? null" :speed="speed" />
            <VmNotes :vm-id="id" :notes="config.notes" :save="saveNotes" />
          </div>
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
import { toApiError } from '../api'
import SerialPanel from '../components/SerialPanel.vue'
import VmCrashPanel from '../components/detail/VmCrashPanel.vue'
import VmHero from '../components/detail/VmHero.vue'
import MTabs from '../components/ui/MTabs.vue'
import { call } from '../api'
import { commands } from '../bindings'
import VmNotes from '../components/detail/VmNotes.vue'
import VmSpecGrid from '../components/detail/VmSpecGrid.vue'
import { vmSpeed, type Speed } from '../components/detail/speed'
import { useHostStore } from '../stores/host'
import MConfirmDialog from '../components/ui/MConfirmDialog.vue'
import MEmptyState from '../components/ui/MEmptyState.vue'
import type { DotState } from '../components/ui/MStatusDot.vue'
import { useLibraryStore, type VmConfig, type VmEntry } from '../stores/library'
import { useRunnerStore } from '../stores/runner'
import { useToastsStore } from '../stores/toasts'
import { isStoppedState } from '../vmState'

type Action = 'start' | 'stop' | 'pause' | 'resume' | 'reset' | 'force-stop'

const VERB: Record<Action, string> = {
  start: 'start',
  stop: 'shut down',
  pause: 'pause',
  resume: 'resume',
  reset: 'reset',
  'force-stop': 'force stop',
}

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
    VmNotes,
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
        { id: 'serial', label: 'Serial' },
      ],
    }
  },
  computed: {
    ...mapState(useLibraryStore, ['vms', 'loaded', 'drives']),
    ...mapState(useHostStore, { hostInfo: 'info' }),
    ...mapState(useRunnerStore, ['runOf']),
    entry(): VmEntry | undefined {
      return this.vms.find((v) => v.config?.id === this.id)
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
    async openLog() {
      try {
        await call(commands.openVmLog, this.id)
      } catch (error) {
        this.toast({
          kind: 'error',
          title: 'Could not open the log',
          message: toApiError(error).message,
        })
      }
    },
    ...mapActions(useLibraryStore, ['ensureLoaded', 'saveNotes']),
    ...mapActions(useHostStore, { ensureHost: 'ensureLoaded' }),
    ...mapActions(useRunnerStore, ['start', 'shutDown', 'pause', 'resume', 'reset', 'forceStop']),
    ...mapActions(useToastsStore, { toast: 'push' }),
    onConfirm() {
      const action = this.confirming
      this.confirming = null
      if (action) void this.act(action)
    },
    async act(action: Action) {
      const id = this.id
      const name = this.config?.name ?? 'VM'
      this.busy = action !== 'stop' // a shutdown can take a minute; the state shows Shutting down…
      try {
        switch (action) {
          case 'start':
            this.shutdownTimedOut = false
            await this.start(id)
            break
          case 'stop':
            if ((await this.shutDown(id)) === 'timed_out') {
              this.shutdownTimedOut = true
              this.toast({
                kind: 'warning',
                title: `${name} did not shut down`,
                message: 'The guest ignored the request. Force stop ends it at once.',
              })
            }
            break
          case 'pause':
            await this.pause(id)
            break
          case 'resume':
            await this.resume(id)
            break
          case 'reset':
            await this.reset(id)
            break
          case 'force-stop':
            await this.forceStop(id)
            break
        }
      } catch (error) {
        this.toast({
          kind: 'error',
          title: `Could not ${VERB[action]} ${name}`,
          message: toApiError(error).message,
        })
      } finally {
        this.busy = false
      }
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
