<template>
  <MEmptyState
    v-if="kind === 'no-vms'"
    title="Create your first VM"
    description="Run Linux, Windows or BSD side by side with your Mac. Pick an operating system and Jellybean sets up the rest."
    data-test="empty-no-vms"
  >
    <template #art><EmptyArt terminal="no machines yet" /></template>
    <template #actions>
      <div class="empty__stack">
        <MButton variant="primary" size="lg" data-test="create-first" @click="$emit('create')">
          <template #icon><Plus /></template>
          Create your first VM
        </MButton>
        <SetupChecklist
          v-if="setup.some((i) => i.status !== 'ok')"
          compact
          :items="setup"
          :checking="checking"
          class="empty__setup"
          @recheck="$emit('recheck')"
        />
      </div>
    </template>
  </MEmptyState>

  <MEmptyState v-else :title="title" data-test="empty-qemu">
    <template #art><EmptyArt mark="terminal" :terminal="terminalLine" /></template>
    {{ intro }}
    <template #actions>
      <SetupChecklist :items="setup" :checking="checking" @recheck="$emit('recheck')" />
    </template>
  </MEmptyState>
</template>

<script lang="ts">
import { defineComponent, type PropType } from 'vue'
import { Plus } from 'lucide-vue-next'
import EmptyArt from './EmptyArt.vue'
import SetupChecklist from './SetupChecklist.vue'
import MButton from '../ui/MButton.vue'
import MEmptyState from '../ui/MEmptyState.vue'
import type { EmptyKind } from './emptyKind'
import type { SetupItem } from './setupChecks'

/**
 * Main-pane empty states: no VMs yet (with anything optional still to install), or the
 * first-run setup when QEMU or its firmware is missing or QEMU is too old.
 */
export default defineComponent({
  name: 'LibraryEmptyState',
  components: { EmptyArt, MButton, MEmptyState, Plus, SetupChecklist },
  props: {
    kind: { type: String as PropType<EmptyKind>, required: true },
    /** The setup checklist (empty until the host was checked). */
    setup: { type: Array as PropType<SetupItem[]>, default: () => [] },
    checking: { type: Boolean, default: false },
  },
  emits: ['create', 'recheck'],
  computed: {
    title(): string {
      return {
        'no-qemu': 'QEMU is not installed',
        'old-qemu': 'QEMU needs an update',
        'no-firmware': 'QEMU’s UEFI firmware is missing',
        'no-vms': '',
      }[this.kind]
    },
    terminalLine(): string {
      return {
        'no-qemu': 'qemu not found',
        'old-qemu': 'qemu is too old',
        'no-firmware': 'edk2 firmware not found',
        'no-vms': '',
      }[this.kind]
    },
    intro(): string {
      return this.kind === 'no-firmware'
        ? 'Virtual machines start from UEFI firmware that comes with QEMU. Install what is missing, then check again.'
        : 'Jellybean runs virtual machines with QEMU. Install what is missing, then check again.'
    },
  },
})
</script>

<style scoped>
.empty__stack {
  display: flex;
  flex-direction: column;
  align-items: center;
}
.empty__setup {
  margin-top: var(--space-6);
}
</style>
