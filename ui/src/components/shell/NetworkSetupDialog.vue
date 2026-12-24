<template>
  <MDialog
    :open="!!setup"
    title="Set up networking?"
    size="sm"
    :persistent="!!busy"
    @update:open="(open: boolean) => !open && cancelSetup()"
  >
    <div v-if="setup" class="setup" data-test="network-setup">
      <p class="setup__text">
        {{ setup.vmName }} uses
        {{ setup.needs.length === 1 ? 'a network that is' : 'networks that are' }}
        not set up on this Mac yet:
      </p>
      <ul class="setup__list">
        <li v-for="need in setup.needs" :key="need.key">{{ need.title }}</li>
      </ul>
      <p class="setup__hint">
        <template v-if="needsBinary">
          Jellybean installs socket_vmnet with Homebrew, then macOS asks for your password once.
        </template>
        <template v-else>
          Jellybean sets {{ one ? 'it' : 'them' }} up now; macOS asks for your password once.
          {{ one ? 'It stays' : 'They stay' }} on (also after a restart) until you turn
          {{ one ? 'it' : 'them' }} off in Preferences → Network.
        </template>
      </p>
      <p v-if="notice" class="setup__hint" data-test="network-setup-notice">{{ notice }}</p>
      <p v-if="error" class="setup__error" role="alert" data-test="network-setup-error">
        {{ error }}
      </p>
    </div>
    <template #footer>
      <MButton variant="ghost" :disabled="!!busy" @click="cancelSetup">Cancel</MButton>
      <MButton
        variant="primary"
        :disabled="!!busy"
        data-test="network-setup-confirm"
        @click="confirmSetup"
      >
        {{ busyLabel }}
      </MButton>
    </template>
  </MDialog>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapActions, mapState } from 'pinia'
import { useNetworkStore } from '../../stores/network'
import MButton from '../ui/MButton.vue'
import MDialog from '../ui/MDialog.vue'

/** Asked before starting a VM whose Shared or Bridged network isn't set up (`ensureFor`). */
export default defineComponent({
  name: 'NetworkSetupDialog',
  components: { MButton, MDialog },
  computed: {
    ...mapState(useNetworkStore, ['setup', 'busy', 'error', 'notice', 'status', 'binaryReady']),
    /** Known to need the Homebrew install first (unknown until the status has loaded). */
    needsBinary(): boolean {
      return !!this.status && !this.binaryReady
    },
    one(): boolean {
      return this.setup?.needs.length === 1
    },
    busyLabel(): string {
      if (this.busy === 'install') return 'Installing socket_vmnet…'
      if (this.busy === 'apply') return 'Waiting for your password…'
      return 'Set up and start'
    },
  },
  methods: {
    ...mapActions(useNetworkStore, ['confirmSetup', 'cancelSetup']),
  },
})
</script>

<style scoped>
.setup {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}
.setup__text,
.setup__hint,
.setup__error {
  margin: 0;
}
.setup__list {
  margin: 0;
  padding-left: var(--space-5);
  font-weight: var(--weight-medium);
}
.setup__hint {
  color: var(--text-muted);
  font-size: var(--text-sm);
}
.setup__error {
  color: var(--danger);
  font-size: var(--text-sm);
}
</style>
