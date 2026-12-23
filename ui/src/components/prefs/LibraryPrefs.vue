<template>
  <div class="tab">
    <section class="prefs__section">
      <h3 class="tab__label">VM library</h3>
      <div class="prefs__path" data-test="library-path">
        <span>{{ libraryDir ?? '—' }}</span>
        <MBadge v-if="usesDefaultLibrary">Default</MBadge>
      </div>
      <span class="tab__hint">
        Every VM is a <code>.jellybean</code> folder in here. Moving the library moves the VMs with
        it; ISOs elsewhere stay where they are.
      </span>
      <div class="prefs__actions">
        <MButton :disabled="!!blocked || moving" data-test="library-move" @click="chooseTarget">
          Move…
        </MButton>
        <MButton
          v-if="!usesDefaultLibrary && defaultLibrary"
          variant="ghost"
          :disabled="!!blocked || moving"
          data-test="library-default"
          @click="planFor(defaultLibrary)"
        >
          Move back to the default folder
        </MButton>
      </div>
      <p v-if="blocked" class="tab__hint" data-test="library-blocked">{{ blocked }}</p>
      <div v-if="moving" class="library__progress" data-test="library-progress">
        <progress max="100" :value="percent" aria-label="Moving the library" />
        <span class="tab__hint">Moving… {{ Math.round(percent) }} %</span>
      </div>
      <p v-if="error" class="prefs__error" role="alert" data-test="library-error">{{ error }}</p>
    </section>

    <MConfirmDialog
      :open="!!pending"
      title="Move the VM library?"
      :message="confirmText"
      confirm-label="Move"
      @update:open="pending = null"
      @confirm="move"
    />
  </div>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapActions, mapState } from 'pinia'
import { open } from '@tauri-apps/plugin-dialog'
import { toApiError } from '../../api'
import type { LibraryMovePlan } from '../../bindings'
import { formatBytes } from '../../format'
import { newOpId, useOpsStore } from '../../stores/ops'
import { usePrefsStore } from '../../stores/prefs'
import { useVmsStore } from '../../stores/vms'
import { isStoppedState } from '../../vmState'
import MBadge from '../ui/MBadge.vue'
import MButton from '../ui/MButton.vue'
import MConfirmDialog from '../ui/MConfirmDialog.vue'

/** Where the VMs live, and moving them somewhere else. */
export default defineComponent({
  name: 'LibraryPrefs',
  components: { MBadge, MButton, MConfirmDialog },
  data() {
    return {
      pending: null as { to: string; plan: LibraryMovePlan } | null,
      opId: null as string | null,
      error: null as string | null,
    }
  },
  computed: {
    ...mapState(usePrefsStore, ['libraryDir', 'usesDefaultLibrary', 'defaultLibrary']),
    ...mapState(useVmsStore, ['vms', 'runOf']),
    ...mapState(useOpsStore, ['ops']),
    /** Why the library can't move now, or null. */
    blocked(): string | null {
      const active = this.vms.filter(
        (v) => v.config && !isStoppedState(this.runOf(v.config.id).state.state),
      ).length
      if (!active) return null
      return active === 1
        ? 'A VM is running. Shut it down to move the library.'
        : `${active} VMs are running. Shut them down to move the library.`
    },
    moving(): boolean {
      return !!this.opId && this.ops[this.opId]?.state === 'running'
    },
    percent(): number {
      return this.opId ? (this.ops[this.opId]?.percent ?? 0) : 0
    },
    confirmText(): string {
      if (!this.pending) return ''
      const { to, plan } = this.pending
      const what =
        plan.vms === 0
          ? 'The library is empty, so only the setting changes.'
          : `${plan.vms === 1 ? '1 VM' : `${plan.vms} VMs`} (${formatBytes(plan.bytes)}) will move to ${to}.`
      const how =
        plan.vms === 0
          ? ''
          : plan.same_volume
            ? ' It is on the same disk, so this is quick.'
            : ' That is another disk: every VM is copied there, then deleted here. This can take a while; the VMs stay here if it fails.'
      return what + how
    },
  },
  methods: {
    ...mapActions(usePrefsStore, ['planMove', 'moveLibrary']),
    ...mapActions(useVmsStore, { reloadVms: 'load' }),
    async chooseTarget() {
      this.error = null
      const to = await open({ multiple: false, directory: true, title: 'Move the VM library to' })
      if (typeof to === 'string') await this.planFor(to)
    },
    async planFor(to: string) {
      this.error = null
      try {
        this.pending = { to, plan: await this.planMove(to) }
      } catch (error) {
        this.error = toApiError(error).message
      }
    },
    async move() {
      if (!this.pending) return
      const { to } = this.pending
      this.pending = null
      const ops = useOpsStore()
      const opId = ops.start('Moving the VM library', newOpId())
      this.opId = opId
      try {
        await this.moveLibrary(opId, to)
        ops.finish(opId)
        await this.reloadVms()
      } catch (error) {
        const message = toApiError(error).message
        ops.fail(opId, message)
        this.error = message
      } finally {
        ops.remove(opId)
        this.opId = null
      }
    },
  },
})
</script>

<style src="../settings/tabs/tab.css" scoped></style>
<style src="./prefs.css" scoped></style>
<style scoped>
.library__progress {
  display: flex;
  align-items: center;
  gap: var(--space-3);
}
.library__progress progress {
  flex: 1;
  accent-color: var(--primary);
}
</style>
