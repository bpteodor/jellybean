<template>
  <div class="step">
    <h3 class="step__title">How should this VM run?</h3>
    <div
      class="step__choices"
      role="radiogroup"
      aria-label="Virtualize or emulate"
      @keydown="onRadioKeys"
    >
      <WizardChoice
        :title="`Virtualize ${archText(hostArch)}`"
        :description="virtualizeText"
        :selected="mode === 'virtualize'"
        :tag="hostNative ? 'fast' : ''"
        tag-tone="success"
        data-test="mode-virtualize"
        @select="chooseMode('virtualize')"
      >
        <template #icon><Zap /></template>
      </WizardChoice>
      <WizardChoice
        :title="`Emulate ${archText(otherArch)}`"
        :description="emulateText"
        :selected="mode === 'emulate'"
        tag="slower"
        tag-tone="warning"
        data-test="mode-emulate"
        @select="chooseMode('emulate')"
      >
        <template #icon><Cpu /></template>
      </WizardChoice>
    </div>
  </div>
</template>

<script lang="ts">
import { onRadioGroupKeydown } from '../../ui/radioGroup'
import { defineComponent } from 'vue'
import { mapActions, mapState } from 'pinia'
import { Cpu, Zap } from 'lucide-vue-next'
import type { Arch } from '../../../bindings'
import { useVmsStore } from '../../../stores/vms'
import { useWizardStore } from '../../../stores/wizard'
import WizardChoice from '../WizardChoice.vue'

const ARCH_TEXT: Record<Arch, string> = { aarch64: 'ARM (AArch64)', x86_64: 'x86_64' }

/** Step 1: same architecture as the Mac (hypervisor) or the other one (emulation). */
export default defineComponent({
  name: 'ModeStep',
  components: { Cpu, WizardChoice, Zap },
  computed: {
    ...mapState(useWizardStore, ['mode', 'hostArch']),
    ...mapState(useVmsStore, ['hostInfo']),
    otherArch(): Arch {
      return this.hostArch === 'aarch64' ? 'x86_64' : 'aarch64'
    },
    hostNative(): boolean {
      return !!this.hostInfo?.guests.find((g) => g.arch === this.hostArch)?.native
    },
    virtualizeText(): string {
      return this.hostNative
        ? `Runs ${ARCH_TEXT[this.hostArch]} guests on your Mac's hypervisor at near-native speed. The best choice when the OS exists for this architecture.`
        : `Runs ${ARCH_TEXT[this.hostArch]} guests. No hypervisor was found, so QEMU emulates them.`
    },
    emulateText(): string {
      return `Runs ${ARCH_TEXT[this.otherArch]} guests with QEMU's emulator (TCG). Works, but several times slower — fine for servers and tools.`
    },
  },
  methods: {
    onRadioKeys: onRadioGroupKeydown,
    ...mapActions(useWizardStore, ['chooseMode']),
    archText(arch: Arch): string {
      return ARCH_TEXT[arch]
    },
  },
})
</script>

<style src="./step.css" scoped></style>
