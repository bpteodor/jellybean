<template>
  <NewVmWizard
    :open="open"
    :steps="steps"
    :model-value="step"
    :dirty="dirty"
    :busy="creating"
    :progress="progress"
    :error="createError ?? ''"
    @create="onCreate"
    @update:model-value="onStep"
    @update:open="(value: boolean) => (value ? null : close())"
  >
    <template #mode><ModeStep /></template>
    <template #os><OsStep /></template>
    <template #boot><BootStep /></template>
    <template #hardware><HardwareStep /></template>
    <template #storage><StorageStep /></template>
    <template #sharing><SharingStep /></template>
    <template #summary><SummaryStep /></template>
  </NewVmWizard>

  <MConfirmDialog
    :open="createdVm !== null"
    :title="`${createdVm?.name ?? 'The VM'} is ready`"
    :message="startMessage"
    confirm-label="Start now"
    cancel-label="Not now"
    data-test="start-offer"
    @confirm="startCreated"
    @update:open="createdVm = null"
  />
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapActions, mapState } from 'pinia'
import { useWizardStore, WIZARD_STEPS, type WizardStepId } from '../../stores/wizard'
import { runVmAction } from '../../vmActions'
import MConfirmDialog from '../ui/MConfirmDialog.vue'
import NewVmWizard, { type WizardStep } from './NewVmWizard.vue'
import BootStep from './steps/BootStep.vue'
import HardwareStep from './steps/HardwareStep.vue'
import ModeStep from './steps/ModeStep.vue'
import OsStep from './steps/OsStep.vue'
import SharingStep from './steps/SharingStep.vue'
import StorageStep from './steps/StorageStep.vue'
import SummaryStep from './steps/SummaryStep.vue'

/** The New VM wizard wired to the `wizard` store. */
export default defineComponent({
  name: 'NewVmFlow',
  components: {
    BootStep,
    MConfirmDialog,
    HardwareStep,
    ModeStep,
    NewVmWizard,
    OsStep,
    SharingStep,
    StorageStep,
    SummaryStep,
  },
  data() {
    return {
      /** The VM just created, while "Start now?" is asked. */
      createdVm: null as { id: string; name: string; boots: boolean } | null,
    }
  },
  computed: {
    ...mapState(useWizardStore, [
      'open',
      'step',
      'dirty',
      'valid',
      'creating',
      'progress',
      'createError',
      'bootKind',
    ]),
    startMessage(): string {
      return this.createdVm?.boots === false
        ? 'It has no boot media yet: attach an ISO from its context menu first, or start it to reach the firmware.'
        : 'Start it now to boot from the media you chose? You can follow the boot in the Serial tab.'
    },
    steps(): WizardStep[] {
      return WIZARD_STEPS.map((s) => ({ ...s, valid: this.valid[s.id] }))
    },
  },
  methods: {
    ...mapActions(useWizardStore, ['goTo', 'close', 'create']),
    async onCreate() {
      const boots = this.bootKind !== 'none'
      const entry = await this.create()
      const id = entry?.config?.id
      if (!entry || !id) return
      this.close()
      void this.$router.push(`/vm/${id}`)
      this.createdVm = { id, name: entry.config!.name, boots }
    },
    async startCreated() {
      const vm = this.createdVm
      this.createdVm = null
      if (vm) await runVmAction('start', vm.id, vm.name)
    },
    onStep(id: string) {
      this.goTo(id as WizardStepId)
    },
  },
})
</script>
