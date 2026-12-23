<template>
  <div v-if="draft" class="tab">
    <div class="tab__grid">
      <MSelect
        v-model="draft.network.mode"
        label="Network"
        :options="networkOptions"
        :disabled="locked"
        hint="Shared: the guest reaches the internet through your Mac."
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

    <section class="tab__readonly">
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
import { Plus, RefreshCw, Trash2 } from 'lucide-vue-next'
import { useSettingsStore } from '../../../stores/settings'
import MButton from '../../ui/MButton.vue'
import MIconButton from '../../ui/MIconButton.vue'
import MNumberInput from '../../ui/MNumberInput.vue'
import MSelect from '../../ui/MSelect.vue'
import { NETWORK_OPTIONS, nicOptions, type Option } from '../options'

/** Network mode, card, MAC address and port forwards. */
export default defineComponent({
  name: 'NetworkTab',
  components: { MButton, MIconButton, MNumberInput, MSelect, Plus, RefreshCw, Trash2 },
  data() {
    return {
      networkOptions: NETWORK_OPTIONS,
      protocols: [
        { value: 'tcp', label: 'TCP' },
        { value: 'udp', label: 'UDP' },
      ],
    }
  },
  computed: {
    ...mapState(useSettingsStore, ['draft', 'locked', 'issues']),
    off(): boolean {
      return this.draft?.network.mode === 'none'
    },
    nics(): Option[] {
      return this.draft ? nicOptions(this.draft.network.nic_model) : []
    },
  },
  methods: {
    ...mapActions(useSettingsStore, ['regenerateMac', 'addForward', 'removeForward']),
  },
})
</script>

<style src="./tab.css" scoped></style>
<style scoped>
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
