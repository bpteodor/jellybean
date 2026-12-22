<template>
  <section class="vm-detail" data-test="vm-detail">
    <MEmptyState
      v-if="loaded && !entry"
      compact
      title="VM not found"
      description="It may have been deleted or moved."
    />
    <template v-else-if="config">
      <h1 class="vm-detail__name">{{ config.name }}</h1>
    </template>
  </section>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapActions, mapState } from 'pinia'
import MEmptyState from '../components/ui/MEmptyState.vue'
import { useLibraryStore, type VmConfig, type VmEntry } from '../stores/library'

/** The selected VM's page (route `/vm/:id`). Filled in by M3.4. */
export default defineComponent({
  name: 'VmDetailView',
  components: { MEmptyState },
  props: {
    id: { type: String, required: true },
  },
  computed: {
    ...mapState(useLibraryStore, ['vms', 'loaded']),
    entry(): VmEntry | undefined {
      return this.vms.find((v) => v.config?.id === this.id)
    },
    config(): VmConfig | null {
      return this.entry?.config ?? null
    },
  },
  mounted() {
    void this.ensureLoaded()
  },
  methods: {
    ...mapActions(useLibraryStore, ['ensureLoaded']),
  },
})
</script>

<style scoped>
.vm-detail__name {
  margin: 0;
  font-size: var(--text-2xl);
}
</style>
