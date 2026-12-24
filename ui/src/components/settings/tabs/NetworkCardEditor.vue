<template>
  <section v-if="net" class="card" :data-test="`net-card-${index}`">
    <header class="card__head">
      <h3 class="card__title">
        Card {{ index + 1 }}
        <span class="card__summary">{{ summary }}</span>
      </h3>
      <MIconButton
        :label="`Remove card ${index + 1}`"
        size="sm"
        :disabled="locked"
        :data-test="`remove-net-${index}`"
        @click="removeNetwork(index)"
      >
        <Trash2 />
      </MIconButton>
    </header>
    <div class="tab__grid">
      <MSelect
        v-model="net.mode"
        label="Network"
        :options="networkOptions"
        :disabled="locked"
        :hint="modeHint"
        data-test="set-net-mode"
      />
      <MSelect
        v-model="net.nic_model"
        label="Card model"
        :options="nics"
        :disabled="locked"
        hint="VirtIO is fastest; Intel cards suit guests without VirtIO drivers."
        data-test="set-nic"
      />
    </div>
    <MTextInput
      v-if="net.mode === 'vmnet_bridged'"
      :model-value="net.bridge_interface ?? ''"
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
      <h4 class="tab__label">socket_vmnet</h4>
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
          <MButton size="sm" variant="ghost" data-test="vmnet-recheck" @click="loadHost">
            <template #icon><RefreshCw /></template>
            Check again
          </MButton>
        </div>
      </template>
    </section>
    <div class="tab__readonly">
      <span class="tab__label">MAC address</span>
      <span class="network__mac">
        <code data-test="set-mac">{{ net.mac }}</code>
        <MButton
          size="sm"
          variant="ghost"
          :disabled="locked"
          data-test="regenerate-mac"
          @click="regenerateMac(index)"
        >
          <template #icon><RefreshCw /></template>
          New address
        </MButton>
      </span>
      <span v-if="issues[`mac-${index}`]" class="network__issue" role="alert">
        {{ issues[`mac-${index}`] }}
      </span>
      <span v-else class="tab__hint">Kept stable so the guest keeps its IP address.</span>
    </div>

    <section v-if="net.mode === 'user'" class="tab__readonly">
      <h4 class="tab__label">Port forwarding</h4>
      <span class="tab__hint">
        Reach a service in the guest from your Mac at <code>localhost:&lt;host port&gt;</code>.
        Forwarded ports listen on this Mac only, never on your network.
      </span>
      <table v-if="net.port_forwards.length" class="forwards" data-test="forwards">
        <thead>
          <tr>
            <th scope="col">Protocol</th>
            <th scope="col">Host port</th>
            <th scope="col">Guest port</th>
            <th scope="col"><span class="visually-hidden">Remove</span></th>
          </tr>
        </thead>
        <tbody>
          <template v-for="(forward, i) in net.port_forwards" :key="i">
            <tr :data-test="`forward-${i}`">
              <td>
                <MSelect
                  v-model="forward.protocol"
                  :aria-label="`Protocol of forward ${i + 1}`"
                  :options="protocols"
                  :disabled="locked"
                />
              </td>
              <td>
                <MNumberInput
                  v-model="forward.host_port"
                  :aria-label="`Host port of forward ${i + 1}`"
                  :min="1"
                  :max="65535"
                  :disabled="locked"
                />
              </td>
              <td>
                <MNumberInput
                  v-model="forward.guest_port"
                  :aria-label="`Guest port of forward ${i + 1}`"
                  :min="1"
                  :max="65535"
                  :disabled="locked"
                />
              </td>
              <td>
                <MIconButton
                  :label="`Remove forward ${i + 1}`"
                  size="sm"
                  :disabled="locked"
                  @click="removeForward(index, i)"
                >
                  <Trash2 />
                </MIconButton>
              </td>
            </tr>
            <tr v-if="issues[`forward-${index}-${i}`]" class="forwards__issue">
              <td colspan="4" role="alert">{{ issues[`forward-${index}-${i}`] }}</td>
            </tr>
          </template>
        </tbody>
      </table>
      <div>
        <MButton size="sm" :disabled="locked" data-test="add-forward" @click="addForward(index)">
          <template #icon><Plus /></template>
          Add forward
        </MButton>
      </div>
    </section>
  </section>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapActions, mapState } from 'pinia'
import { Copy, Plus, RefreshCw, Trash2 } from 'lucide-vue-next'
import type { NetworkConfig_Serialize } from '../../../bindings'
import { copyText } from '../../../format'
import { useSettingsStore } from '../../../stores/settings'
import { useVmsStore } from '../../../stores/vms'
import MButton from '../../ui/MButton.vue'
import MIconButton from '../../ui/MIconButton.vue'
import MNumberInput from '../../ui/MNumberInput.vue'
import MSelect from '../../ui/MSelect.vue'
import MTextInput from '../../ui/MTextInput.vue'
import { cardLabel, networkHint, networkOptions, vmnetStatus, type VmnetStatus } from '../network'
import { nicOptions, type Option } from '../options'

/** One network card of the draft: mode, model, MAC, and port forwards or the vmnet status. */
export default defineComponent({
  name: 'NetworkCardEditor',
  components: {
    Copy,
    MButton,
    MIconButton,
    MNumberInput,
    MSelect,
    MTextInput,
    Plus,
    RefreshCw,
    Trash2,
  },
  props: {
    /** The card's index in `draft.networks`. */
    index: { type: Number, required: true },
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
    ...mapState(useVmsStore, ['hostInfo']),
    net(): NetworkConfig_Serialize | null {
      return this.draft?.networks[this.index] ?? null
    },
    summary(): string {
      return this.net ? cardLabel(this.net) : ''
    },
    networkOptions(): Option[] {
      return networkOptions()
    },
    modeHint(): string {
      return this.net ? networkHint(this.net.mode) : ''
    },
    vmnet(): VmnetStatus | null {
      return this.net ? vmnetStatus(this.net, this.hostInfo?.vmnet ?? null) : null
    },
    interfaceHint(): string {
      const found = this.hostInfo?.vmnet.bridged.map((b) => b.interface) ?? []
      return found.length
        ? `socket_vmnet bridges ${found.join(', ')}. Wi-Fi or Ethernet is usually en0.`
        : 'The Mac interface to join, like en0 (Wi-Fi or Ethernet).'
    },
    nics(): Option[] {
      return this.net ? nicOptions(this.net.nic_model) : []
    },
  },
  watch: {
    /** Bridged mode starts on en0 (the usual Wi-Fi / Ethernet interface). */
    'net.mode'(mode: string) {
      if (mode === 'vmnet_bridged' && this.net && !this.net.bridge_interface)
        this.net.bridge_interface = this.hostInfo?.vmnet.bridged[0]?.interface ?? 'en0'
    },
  },
  methods: {
    ...mapActions(useSettingsStore, [
      'regenerateMac',
      'addForward',
      'removeForward',
      'removeNetwork',
    ]),
    ...mapActions(useVmsStore, ['loadHost']),
    setInterface(value: string) {
      if (this.net) this.net.bridge_interface = value.trim()
    },
    async copySetup() {
      if (!this.vmnet) return
      await copyText(this.vmnet.setup.join('\n'))
      this.copied = true
      setTimeout(() => (this.copied = false), 1500)
    },
  },
})
</script>

<style src="./tab.css" scoped></style>
<style scoped>
.card {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
  padding: var(--space-4);
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
}
.card__head {
  display: flex;
  align-items: center;
  justify-content: space-between;
}
.card__title {
  margin: 0;
  font-size: var(--text-base);
  font-weight: var(--weight-semibold, 600);
}
.card__summary {
  margin-left: var(--space-2);
  color: var(--text-muted);
  font-weight: var(--weight-regular, 400);
}
.network__issue {
  color: var(--danger);
  font-size: var(--text-sm);
}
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
