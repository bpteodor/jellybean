<template>
  <div v-if="draft" class="tab">
    <div class="tab__toggle">
      <MToggle
        :model-value="experimentalNetworking"
        label="Experimental: vmnet networking"
        data-test="set-net-experimental"
        @update:model-value="setExperimentalNetworking"
      />
      <span class="tab__hint">
        Offers vmnet shared and bridged modes. They need the socket_vmnet helper (installed once,
        with an administrator password).
      </span>
    </div>
    <div class="tab__grid">
      <MSelect
        v-model="draft.network.mode"
        label="Network"
        :options="networkOptions"
        :disabled="locked"
        :hint="modeHint"
        data-test="set-net-mode"
      />
      <MSelect
        v-model="draft.network.nic_model"
        label="Network card"
        :options="nics"
        :disabled="locked || off"
        hint="VirtIO is fastest; Intel cards suit guests without VirtIO drivers."
        data-test="set-nic"
      />
    </div>
    <MTextInput
      v-if="draft.network.mode === 'vmnet_bridged'"
      :model-value="draft.network.bridge_interface ?? ''"
      label="Bridge to interface"
      placeholder="en0"
      :hint="interfaceHint"
      :disabled="locked"
      :maxlength="15"
      data-test="set-bridge-interface"
      @update:model-value="setInterface"
    />
    <section
      v-if="vmnet"
      class="tab__readonly network__vmnet"
      :class="{ 'network__vmnet--missing': !vmnet.ready }"
      data-test="vmnet-status"
    >
      <h2 class="tab__label">socket_vmnet</h2>
      <span v-if="vmnet.ready" class="tab__hint">
        Ready: the VM connects to <code>{{ vmnet.socket }}</code>.
      </span>
      <template v-else>
        <span class="tab__hint">
          Not set up on this Mac: the VM won't start in this mode until it is. Run once in Terminal
          (Jellybean never asks for your password itself):
        </span>
        <div class="network__setup">
          <code data-test="vmnet-setup">{{ vmnet.setup.join('\n') }}</code>
          <MButton size="sm" data-test="copy-vmnet-setup" @click="copySetup">
            <template #icon><Copy /></template>
            {{ copied ? 'Copied' : 'Copy' }}
          </MButton>
        </div>
        <span class="tab__hint">
          Then check again. Expected socket: <code>{{ vmnet.socket }}</code>
        </span>
        <div>
          <MButton size="sm" variant="ghost" data-test="vmnet-recheck" @click="recheck">
            <template #icon><RefreshCw /></template>
            Check again
          </MButton>
        </div>
      </template>
    </section>
    <div class="tab__readonly">
      <span class="tab__label">MAC address</span>
      <span class="network__mac">
        <code data-test="set-mac">{{ draft.network.mac }}</code>
        <MButton
          size="sm"
          variant="ghost"
          :disabled="locked || off"
          data-test="regenerate-mac"
          @click="regenerateMac"
        >
          <template #icon><RefreshCw /></template>
          New address
        </MButton>
      </span>
      <span class="tab__hint">Kept stable so the guest keeps its IP address.</span>
    </div>

    <section v-if="!vmnetMode" class="tab__readonly">
      <h2 class="tab__label">Port forwarding</h2>
      <span class="tab__hint">
        Reach a service in the guest from your Mac at <code>localhost:&lt;host port&gt;</code>.
        Forwarded ports listen on this Mac only, never on your network.
      </span>
      <table v-if="draft.network.port_forwards.length" class="forwards" data-test="forwards">
        <thead>
          <tr>
            <th scope="col">Protocol</th>
            <th scope="col">Host port</th>
            <th scope="col">Guest port</th>
            <th scope="col"><span class="visually-hidden">Remove</span></th>
          </tr>
        </thead>
        <tbody>
          <template v-for="(forward, index) in draft.network.port_forwards" :key="index">
            <tr :data-test="`forward-${index}`">
              <td>
                <MSelect
                  v-model="forward.protocol"
                  :aria-label="`Protocol of forward ${index + 1}`"
                  :options="protocols"
                  :disabled="locked || off"
                />
              </td>
              <td>
                <MNumberInput
                  v-model="forward.host_port"
                  :aria-label="`Host port of forward ${index + 1}`"
                  :min="1"
                  :max="65535"
                  :disabled="locked || off"
                />
              </td>
              <td>
                <MNumberInput
                  v-model="forward.guest_port"
                  :aria-label="`Guest port of forward ${index + 1}`"
                  :min="1"
                  :max="65535"
                  :disabled="locked || off"
                />
              </td>
              <td>
                <MIconButton
                  :label="`Remove forward ${index + 1}`"
                  size="sm"
                  :disabled="locked || off"
                  @click="removeForward(index)"
                >
                  <Trash2 />
                </MIconButton>
              </td>
            </tr>
            <tr v-if="issues[`forward-${index}`]" class="forwards__issue">
              <td colspan="4" role="alert">{{ issues[`forward-${index}`] }}</td>
            </tr>
          </template>
        </tbody>
      </table>
      <div>
        <MButton size="sm" :disabled="locked || off" data-test="add-forward" @click="addForward">
          <template #icon><Plus /></template>
          Add forward
        </MButton>
      </div>
    </section>
  </div>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapActions, mapState } from 'pinia'
import { Copy, Plus, RefreshCw, Trash2 } from 'lucide-vue-next'
import { copyText } from '../../../format'
import { useLayoutStore } from '../../../stores/layout'
import { useSettingsStore } from '../../../stores/settings'
import { useVmsStore } from '../../../stores/vms'
import MButton from '../../ui/MButton.vue'
import MIconButton from '../../ui/MIconButton.vue'
import MNumberInput from '../../ui/MNumberInput.vue'
import MSelect from '../../ui/MSelect.vue'
import MTextInput from '../../ui/MTextInput.vue'
import MToggle from '../../ui/MToggle.vue'
import { isVmnet, networkHint, networkOptions, vmnetStatus, type VmnetStatus } from '../network'
import { nicOptions, type Option } from '../options'

/** Network mode, card, MAC address and port forwards (or the vmnet setup). */
export default defineComponent({
  name: 'NetworkTab',
  components: {
    Copy,
    MButton,
    MIconButton,
    MNumberInput,
    MSelect,
    MTextInput,
    MToggle,
    Plus,
    RefreshCw,
    Trash2,
  },
  data() {
    return {
      copied: false,
      protocols: [
        { value: 'tcp', label: 'TCP' },
        { value: 'udp', label: 'UDP' },
      ],
    }
  },
  computed: {
    ...mapState(useSettingsStore, ['draft', 'locked', 'issues']),
    ...mapState(useLayoutStore, ['experimentalNetworking']),
    ...mapState(useVmsStore, ['hostInfo']),
    off(): boolean {
      return this.draft?.network.mode === 'none'
    },
    vmnetMode(): boolean {
      return !!this.draft && isVmnet(this.draft.network.mode)
    },
    networkOptions(): Option[] {
      return this.draft ? networkOptions(this.experimentalNetworking, this.draft.network.mode) : []
    },
    modeHint(): string {
      return this.draft ? networkHint(this.draft.network.mode) : ''
    },
    vmnet(): VmnetStatus | null {
      return this.draft ? vmnetStatus(this.draft.network, this.hostInfo?.vmnet ?? null) : null
    },
    interfaceHint(): string {
      const found = this.hostInfo?.vmnet.bridged.map((b) => b.interface) ?? []
      return found.length
        ? `socket_vmnet bridges ${found.join(', ')}. Wi-Fi or Ethernet is usually en0.`
        : 'The Mac interface to join, like en0 (Wi-Fi or Ethernet).'
    },
    nics(): Option[] {
      return this.draft ? nicOptions(this.draft.network.nic_model) : []
    },
  },
  watch: {
    /** Bridged mode starts on en0 (the usual Wi-Fi / Ethernet interface). */
    'draft.network.mode'(mode: string) {
      if (mode === 'vmnet_bridged' && this.draft && !this.draft.network.bridge_interface)
        this.draft.network.bridge_interface = this.hostInfo?.vmnet.bridged[0]?.interface ?? 'en0'
    },
  },
  methods: {
    ...mapActions(useSettingsStore, ['regenerateMac', 'addForward', 'removeForward']),
    ...mapActions(useLayoutStore, ['setExperimentalNetworking']),
    ...mapActions(useVmsStore, ['loadHost']),
    setInterface(value: string) {
      if (this.draft) this.draft.network.bridge_interface = value.trim()
    },
    async copySetup() {
      if (!this.vmnet) return
      await copyText(this.vmnet.setup.join('\n'))
      this.copied = true
      setTimeout(() => (this.copied = false), 1500)
    },
    async recheck() {
      await this.loadHost()
    },
  },
})
</script>

<style src="./tab.css" scoped></style>
<style scoped>
.network__vmnet {
  padding: var(--space-3) var(--space-4);
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
}
.network__vmnet--missing {
  background: var(--warning-soft);
}
.network__setup {
  display: flex;
  align-items: flex-start;
  gap: var(--space-3);
}
.network__setup code {
  flex: 1;
  overflow-x: auto;
  white-space: pre;
  font-size: var(--text-sm);
}
.network__mac {
  display: flex;
  align-items: center;
  gap: var(--space-3);
}
.forwards {
  border-collapse: collapse;
  margin: var(--space-2) 0;
}
.forwards th {
  padding: 0 var(--space-3) var(--space-1) 0;
  color: var(--text-muted);
  font-size: var(--text-sm);
  font-weight: var(--weight-medium);
  text-align: left;
}
.forwards td {
  padding: 0 var(--space-3) var(--space-2) 0;
}
.forwards td :deep(.m-field),
.forwards td :deep(select),
.forwards td :deep(input) {
  width: 120px;
}
.forwards__issue td {
  padding-top: 0;
  color: var(--danger);
  font-size: var(--text-sm);
}
.visually-hidden {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip: rect(0 0 0 0);
}
</style>
