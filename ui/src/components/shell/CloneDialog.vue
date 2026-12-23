<template>
  <MDialog
    :open="vmId !== null"
    :title="`Clone ${sourceName}`"
    size="md"
    :persistent="busy"
    @update:open="(open: boolean) => (open ? null : close())"
  >
    <form class="clone" data-test="clone-dialog" @submit.prevent="submit">
      <MTextInput
        v-model="name"
        label="Name of the copy"
        :maxlength="120"
        :disabled="busy"
        :error="name.trim() ? '' : 'Give the copy a name.'"
        data-autofocus
        data-test="clone-name"
      />
      <div
        class="clone__choices"
        role="radiogroup"
        aria-label="Kind of copy"
        @keydown="onRadioKeys"
      >
        <WizardChoice
          title="Full copy"
          description="Copies every disk. Independent of the original; takes as much space as its disks hold."
          :selected="!linked"
          :disabled="busy"
          data-test="clone-full"
          @select="linked = false"
        />
        <WizardChoice
          title="Linked clone"
          description="Instant and small: the copy reads unchanged data from the original's disks. Don't start, change or delete the original afterwards, or the copy breaks."
          :selected="linked"
          :disabled="busy"
          data-test="clone-linked"
          @select="linked = true"
        />
      </div>
      <p class="clone__note">
        The copy gets its own network address (MAC). ISOs are shared, not copied.
      </p>
      <div v-if="progress !== null" class="clone__progress">
        <ProgressBar :percent="progress" label="Cloning" />
        <span>{{ Math.round(progress) }} %</span>
      </div>
      <p v-if="error" class="clone__error" role="alert" data-test="clone-error">{{ error }}</p>
    </form>
    <template #footer>
      <MButton :disabled="busy" @click="close">Cancel</MButton>
      <MButton
        variant="primary"
        :loading="busy"
        :disabled="!name.trim()"
        data-test="clone-submit"
        @click="submit"
      >
        Clone
      </MButton>
    </template>
  </MDialog>
</template>

<script lang="ts">
import { onRadioGroupKeydown } from '../ui/radioGroup'
import { defineComponent } from 'vue'
import { mapActions, mapState } from 'pinia'
import { call, toApiError } from '../../api'
import { commands } from '../../bindings'
import { useLayoutStore } from '../../stores/layout'
import { newOpId, useOpsStore } from '../../stores/ops'
import { useToastsStore } from '../../stores/toasts'
import { useVmsStore } from '../../stores/vms'
import ProgressBar from '../ProgressBar.vue'
import MButton from '../ui/MButton.vue'
import MDialog from '../ui/MDialog.vue'
import MTextInput from '../ui/MTextInput.vue'
import WizardChoice from '../wizard/WizardChoice.vue'

/** Clone… for the VM in `layout.cloneVmId`: name, full or linked copy, progress. */
export default defineComponent({
  name: 'CloneDialog',
  components: { MButton, MDialog, MTextInput, ProgressBar, WizardChoice },
  data() {
    return {
      name: '',
      linked: false,
      opId: null as string | null,
      error: null as string | null,
    }
  },
  computed: {
    ...mapState(useLayoutStore, { vmId: 'cloneVmId' }),
    ...mapState(useVmsStore, ['entryOf']),
    ...mapState(useOpsStore, ['ops']),
    sourceName(): string {
      return (this.vmId && this.entryOf(this.vmId)?.config?.name) || 'VM'
    },
    busy(): boolean {
      return this.opId !== null
    },
    progress(): number | null {
      return this.opId ? (this.ops[this.opId]?.percent ?? 0) : null
    },
  },
  watch: {
    vmId: {
      immediate: true,
      async handler(id: string | null) {
        this.linked = false
        this.error = null
        this.name = id ? `${this.sourceName} copy` : ''
        if (!id) return
        try {
          this.name = await call(commands.suggestCloneName, id)
        } catch {
          // Keep the simple suggestion.
        }
      },
    },
  },
  methods: {
    onRadioKeys: onRadioGroupKeydown,
    ...mapActions(useLayoutStore, ['openClone']),
    close() {
      if (!this.busy) this.openClone(null)
    },
    async submit() {
      const id = this.vmId
      const name = this.name.trim()
      const source = this.sourceName
      if (!id || !name || this.busy) return
      const opId = newOpId()
      this.opId = opId
      this.error = null
      try {
        const entry = await useVmsStore().cloneVm(id, name, this.linked, opId)
        this.opId = null
        useOpsStore().remove(opId)
        this.openClone(null)
        useToastsStore().push({
          kind: 'success',
          title: `Cloned ${source} as ${entry.config?.name ?? name}`,
        })
        if (entry.config?.id) void this.$router.push(`/vm/${entry.config.id}`)
      } catch (error) {
        this.opId = null
        useOpsStore().remove(opId)
        this.error = toApiError(error).message
      }
    },
  },
})
</script>

<style scoped>
.clone {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}
.clone__choices {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}
.clone__choices :deep(.choice) {
  padding: var(--space-3) var(--space-4);
}
.clone__choices :deep(.choice__title) {
  font-size: var(--text-md);
}
.clone__note {
  margin: 0;
  color: var(--text-muted);
  font-size: var(--text-sm);
}
.clone__progress {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  font-family: var(--font-mono);
  font-size: var(--text-sm);
}
.clone__progress .progress {
  flex: 1;
}
.clone__error {
  margin: 0;
  color: var(--danger);
  font-size: var(--text-sm);
}
</style>
