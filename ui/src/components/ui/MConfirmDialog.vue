<template>
  <MDialog :open="open" :title="title" size="sm" :persistent="busy" @update:open="onOpen">
    <p class="m-confirm__message">
      <slot>{{ message }}</slot>
    </p>
    <template #footer>
      <MButton :disabled="busy" @click="cancel">{{ cancelLabel }}</MButton>
      <MButton
        :variant="danger ? 'danger' : 'primary'"
        :loading="busy"
        data-autofocus
        @click="confirm"
      >
        {{ confirmLabel }}
      </MButton>
    </template>
  </MDialog>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import MButton from './MButton.vue'
import MDialog from './MDialog.vue'

/** Yes/no question in a small dialog. Emits `confirm` or `cancel`; `update:open` closes it. */
export default defineComponent({
  name: 'MConfirmDialog',
  components: { MButton, MDialog },
  props: {
    open: { type: Boolean, required: true },
    title: { type: String, required: true },
    message: { type: String, default: '' },
    confirmLabel: { type: String, default: 'OK' },
    cancelLabel: { type: String, default: 'Cancel' },
    danger: { type: Boolean, default: false },
    busy: { type: Boolean, default: false },
  },
  emits: {
    'update:open': (value: boolean) => typeof value === 'boolean',
    confirm: () => true,
    cancel: () => true,
  },
  methods: {
    onOpen(open: boolean) {
      if (!open) this.cancel()
    },
    cancel() {
      this.$emit('cancel')
      this.$emit('update:open', false)
    },
    confirm() {
      this.$emit('confirm')
    },
  },
})
</script>

<style scoped>
.m-confirm__message {
  margin: 0;
  color: var(--text-muted);
  white-space: pre-line;
}
</style>
