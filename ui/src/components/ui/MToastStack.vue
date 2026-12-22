<template>
  <div class="m-toast-stack" aria-live="polite">
    <TransitionGroup name="m-toast">
      <MToast
        v-for="toast in items"
        :key="toast.id"
        :kind="toast.kind"
        :title="toast.title"
        :message="toast.message"
        :tag="toast.tag"
        @dismiss="dismiss(toast.id)"
      />
    </TransitionGroup>
  </div>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapActions, mapState } from 'pinia'
import { useToastsStore } from '../../stores/toasts'
import MToast from './MToast.vue'

/** Renders the `toasts` store in the bottom-right corner. Mount once, in App. */
export default defineComponent({
  name: 'MToastStack',
  components: { MToast },
  computed: {
    ...mapState(useToastsStore, ['items']),
  },
  methods: {
    ...mapActions(useToastsStore, ['dismiss']),
  },
})
</script>

<style scoped>
.m-toast-stack {
  position: fixed;
  right: var(--space-4);
  bottom: var(--space-4);
  z-index: var(--z-toast);
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  gap: var(--space-2);
  pointer-events: none;
}
.m-toast-enter-active,
.m-toast-leave-active {
  transition:
    opacity var(--duration) var(--ease),
    transform var(--duration) var(--ease);
}
.m-toast-enter-from,
.m-toast-leave-to {
  opacity: 0;
  transform: translateX(16px);
}
</style>
