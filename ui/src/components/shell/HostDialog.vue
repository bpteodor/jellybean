<template>
  <MDialog
    :open="open"
    title="About this host"
    size="lg"
    @update:open="$emit('update:open', $event)"
  >
    <HostInfo v-if="open" />
  </MDialog>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import HostInfo from '../HostInfo.vue'
import MDialog from '../ui/MDialog.vue'

/** QEMU version, accelerators, firmware and resources of this computer. */
export default defineComponent({
  name: 'HostDialog',
  components: { HostInfo, MDialog },
  props: {
    open: { type: Boolean, required: true },
  },
  emits: {
    'update:open': (value: boolean) => typeof value === 'boolean',
  },
})
</script>
