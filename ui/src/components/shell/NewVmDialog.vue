<template>
  <MDialog :open="open" title="New VM" size="md" @update:open="$emit('update:open', $event)">
    <CreateVmForm v-if="open" @created="onCreated" @cancel="$emit('update:open', false)" />
  </MDialog>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import type { VmEntry } from '../../stores/vms'
import CreateVmForm from '../CreateVmForm.vue'
import MDialog from '../ui/MDialog.vue'

/** "New VM" until the setup assistant (M4): the create form in a dialog; opens the new VM. */
export default defineComponent({
  name: 'NewVmDialog',
  components: { CreateVmForm, MDialog },
  props: {
    open: { type: Boolean, required: true },
  },
  emits: {
    'update:open': (value: boolean) => typeof value === 'boolean',
  },
  methods: {
    onCreated(entry: VmEntry) {
      this.$emit('update:open', false)
      const id = entry.config?.id
      if (id) void this.$router.push(`/vm/${id}`)
    },
  },
})
</script>
