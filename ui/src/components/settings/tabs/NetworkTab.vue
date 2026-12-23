<template>
  <div v-if="draft" class="tab">
    <div class="tab__grid">
      <MSelect
        v-model="draft.network.mode"
        label="Network"
        :options="networkOptions"
        :disabled="locked"
        data-test="set-net-mode"
      />
      <MSelect
        v-model="draft.network.nic_model"
        label="Network card"
        :options="nics"
        :disabled="locked || draft.network.mode === 'none'"
        data-test="set-nic"
      />
      <div class="tab__readonly">
        <span class="tab__label">MAC address</span>
        <code>{{ draft.network.mac }}</code>
      </div>
    </div>
  </div>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapState } from 'pinia'
import { useSettingsStore } from '../../../stores/settings'
import MSelect from '../../ui/MSelect.vue'
import { NETWORK_OPTIONS, nicOptions, type Option } from '../options'

/** Network mode, card and MAC address. */
export default defineComponent({
  name: 'NetworkTab',
  components: { MSelect },
  data() {
    return { networkOptions: NETWORK_OPTIONS }
  },
  computed: {
    ...mapState(useSettingsStore, ['draft', 'locked']),
    nics(): Option[] {
      return this.draft ? nicOptions(this.draft.network.nic_model) : []
    },
  },
})
</script>

<style src="./tab.css" scoped></style>
