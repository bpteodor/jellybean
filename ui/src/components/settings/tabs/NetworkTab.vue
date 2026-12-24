<template>
  <div v-if="draft" class="tab">
    <p v-if="!draft.networks.length" class="tab__empty" data-test="no-networks">
      No network cards: the guest has no network.
    </p>
    <NetworkCardEditor v-for="index in cards" :key="index" :index="index" />
    <div class="networks__add">
      <MButton :disabled="locked || full" data-test="add-network" @click="addNetwork">
        <template #icon><Plus /></template>
        Add network card
      </MButton>
      <span class="tab__hint">
        {{
          full
            ? `A VM can have at most ${max} cards.`
            : 'Each card is a separate network interface in the guest, in this order.'
        }}
      </span>
    </div>
  </div>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapActions, mapState } from 'pinia'
import { Plus } from 'lucide-vue-next'
import { useSettingsStore } from '../../../stores/settings'
import MButton from '../../ui/MButton.vue'
import { MAX_NETWORKS } from '../network'
import NetworkCardEditor from './NetworkCardEditor.vue'

/** The VM's network cards, each in its own editor, and Add network card. */
export default defineComponent({
  name: 'NetworkTab',
  components: { MButton, NetworkCardEditor, Plus },
  computed: {
    ...mapState(useSettingsStore, ['draft', 'locked']),
    /** The cards' indexes, in order. */
    cards(): number[] {
      return this.draft ? this.draft.networks.map((_, i) => i) : []
    },
    max(): number {
      return MAX_NETWORKS
    },
    full(): boolean {
      return (this.draft?.networks.length ?? 0) >= MAX_NETWORKS
    },
  },
  methods: {
    ...mapActions(useSettingsStore, ['addNetwork']),
  },
})
</script>

<style src="./tab.css" scoped></style>
<style scoped>
.networks__add {
  display: flex;
  align-items: center;
  gap: var(--space-3);
}
</style>
