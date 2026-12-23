<template>
  <MEmptyState
    v-if="kind === 'no-vms'"
    title="Create your first VM"
    description="Run Linux, Windows or BSD side by side with your Mac. Pick an operating system and Jellybean sets up the rest."
    data-test="empty-no-vms"
  >
    <template #art><EmptyArt terminal="no machines yet" /></template>
    <template #actions>
      <MButton variant="primary" size="lg" data-test="create-first" @click="$emit('create')">
        <template #icon><Plus /></template>
        Create your first VM
      </MButton>
    </template>
  </MEmptyState>

  <MEmptyState
    v-else
    :title="kind === 'no-qemu' ? 'QEMU is not installed' : 'QEMU needs an update'"
    data-test="empty-qemu"
  >
    <template #art><EmptyArt mark="terminal" :terminal="qemuTerminal" /></template>
    Jellybean runs virtual machines with QEMU {{ minVersion }} or later.
    {{ kind === 'no-qemu' ? 'Install it' : `Your version is ${currentVersion}; upgrade it` }}
    in three steps:
    <template #actions>
      <ol class="steps">
        <li v-if="isMacHost">
          If you don't have Homebrew yet, install it from
          <a href="https://brew.sh" target="_blank" rel="noreferrer">brew.sh</a>.
        </li>
        <li>
          Open Terminal and run:
          <span class="steps__command">
            <code data-test="install-command">{{ installHint || fallbackHint }}</code>
            <MButton size="sm" data-test="copy-install" @click="copy">
              <template #icon><Check v-if="copied" /><Copy v-else /></template>
              {{ copied ? 'Copied' : 'Copy' }}
            </MButton>
          </span>
        </li>
        <li>
          When it finishes, check again:
          <MButton
            variant="primary"
            size="sm"
            :loading="checking"
            data-test="recheck"
            @click="$emit('recheck')"
          >
            <template #icon><RefreshCw /></template>
            Check again
          </MButton>
        </li>
      </ol>
    </template>
  </MEmptyState>
</template>

<script lang="ts">
import { defineComponent, type PropType } from 'vue'
import { Check, Copy, Plus, RefreshCw } from 'lucide-vue-next'
import EmptyArt from './EmptyArt.vue'
import MButton from '../ui/MButton.vue'
import MEmptyState from '../ui/MEmptyState.vue'
import { copyText } from '../../format'
import type { EmptyKind } from './emptyKind'

/** Main-pane empty states: no VMs yet, or QEMU missing/too old with install steps. */
export default defineComponent({
  name: 'LibraryEmptyState',
  components: { Check, Copy, EmptyArt, MButton, MEmptyState, Plus, RefreshCw },
  props: {
    kind: { type: String as PropType<EmptyKind>, required: true },
    installHint: { type: String as PropType<string | null>, default: null },
    minVersion: { type: String, default: '' },
    currentVersion: { type: String, default: '' },
    hostOs: { type: String, default: 'macos' },
    checking: { type: Boolean, default: false },
  },
  emits: ['create', 'recheck'],
  data() {
    return { copied: false }
  },
  computed: {
    qemuTerminal(): string {
      if (this.kind === 'no-qemu') return 'qemu not found'
      return this.currentVersion ? `qemu ${this.currentVersion} is too old` : 'qemu is too old'
    },
    isMacHost(): boolean {
      return this.hostOs === 'macos'
    },
    fallbackHint(): string {
      return this.isMacHost ? 'brew install qemu' : 'Install QEMU with your package manager'
    },
  },
  methods: {
    async copy() {
      await copyText(this.installHint || this.fallbackHint)
      this.copied = true
      setTimeout(() => (this.copied = false), 1500)
    },
  },
})
</script>

<style scoped>
.steps {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
  margin: 0;
  padding: var(--space-4) var(--space-5) var(--space-4) var(--space-8);
  max-width: 520px;
  text-align: left;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--surface);
}
.steps li {
  padding-left: var(--space-1);
}
.steps__command {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  margin-top: var(--space-2);
}
.steps__command code {
  flex: 1;
  padding: 6px var(--space-2);
  border-radius: var(--radius-sm);
  background: var(--surface-sunken);
  user-select: all;
}
.steps a {
  color: var(--accent);
}
.steps li > .m-button {
  margin-left: var(--space-2);
}
</style>
