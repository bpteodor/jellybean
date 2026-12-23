<template>
  <NewVmWizard
    :open="open"
    :steps="steps"
    :model-value="step"
    :dirty="dirty"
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
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapActions, mapState } from 'pinia'
import { useWizardStore, WIZARD_STEPS, type WizardStepId } from '../../stores/wizard'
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
    HardwareStep,
    ModeStep,
    NewVmWizard,
    OsStep,
    SharingStep,
    StorageStep,
    SummaryStep,
  },
  computed: {
    ...mapState(useWizardStore, ['open', 'step', 'dirty', 'valid']),
    steps(): WizardStep[] {
      return WIZARD_STEPS.map((s) => ({ ...s, valid: this.valid[s.id] }))
    },
  },
  methods: {
    ...mapActions(useWizardStore, ['goTo', 'close']),
    onStep(id: string) {
      this.goTo(id as WizardStepId)
    },
  },
})
</script>
