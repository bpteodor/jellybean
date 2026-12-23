<template>
  <div class="step">
    <h3 class="step__title">Which operating system?</h3>
    <p class="step__lead">
      Jellybean picks devices and sizes that suit it. You can change them later.
    </p>
    <div
      class="step__choices"
      role="radiogroup"
      aria-label="Operating system"
      @keydown="onRadioKeys"
    >
      <WizardChoice
        v-for="option in options"
        :key="option.os"
        :title="option.title"
        :description="option.description"
        :selected="os === option.os"
        :disabled="loadingPreset"
        :data-test="`os-${option.os}`"
        @select="chooseOs(option.os)"
      >
        <template #icon><OsIcon :os="option.os" :size="36" /></template>
      </WizardChoice>
    </div>
    <p v-if="os === 'windows'" class="step__note" data-test="windows-note">
      Windows VMs get a TPM 2.0 and Secure Boot (where QEMU's firmware has it) for Windows 11, and a
      disk setup finds without extra drivers (SATA on x86, NVMe on ARM). For networking, keep the
      <strong>virtio-win</strong> drivers ISO at hand: you can add it on the next step.
    </p>
    <p v-if="error" class="step__error" role="alert">{{ error }}</p>
  </div>
</template>

<script lang="ts">
import { onRadioGroupKeydown } from '../../ui/radioGroup'
import { defineComponent } from 'vue'
import { mapActions, mapState } from 'pinia'
import type { OsKind } from '../../../bindings'
import { useWizardStore } from '../../../stores/wizard'
import OsIcon from '../../art/OsIcon.vue'
import WizardChoice from '../WizardChoice.vue'

/** Step 2: the guest OS. Picking one seeds the draft from its preset. */
export default defineComponent({
  name: 'OsStep',
  components: { OsIcon, WizardChoice },
  data() {
    return {
      options: [
        {
          os: 'linux' as OsKind,
          title: 'Linux',
          description: 'Ubuntu, Debian, Fedora, Alpine… VirtIO devices, UEFI boot.',
        },
        {
          os: 'windows' as OsKind,
          title: 'Windows',
          description: 'Windows 10 / 11 and Windows Server. More memory and a larger disk.',
        },
        {
          os: 'other' as OsKind,
          title: 'Other',
          description: 'BSD, other systems or something to experiment with. Generic devices.',
        },
      ],
    }
  },
  computed: {
    ...mapState(useWizardStore, ['os', 'loadingPreset', 'error']),
  },
  methods: {
    onRadioKeys: onRadioGroupKeydown,
    ...mapActions(useWizardStore, ['chooseOs']),
  },
})
</script>

<style src="./step.css" scoped></style>
