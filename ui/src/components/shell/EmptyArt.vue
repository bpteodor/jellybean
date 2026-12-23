<template>
  <div class="empty-art">
    <NetworkGraph class="empty-art__panel">
      <AppMark v-if="mark === 'app'" :size="40" line />
      <SquareTerminal v-else class="empty-art__icon" aria-hidden="true" />
    </NetworkGraph>
    <MTerminalLine :text="terminal" live data-test="empty-terminal" />
  </div>
</template>

<script lang="ts">
import { defineComponent, type PropType } from 'vue'
import { SquareTerminal } from 'lucide-vue-next'
import AppMark from '../art/AppMark.vue'
import NetworkGraph from '../art/NetworkGraph.vue'
import MTerminalLine from '../ui/MTerminalLine.vue'

/** Empty-state art: a small panel with the network graph, and the view's one terminal line. */
export default defineComponent({
  name: 'EmptyArt',
  components: { AppMark, MTerminalLine, NetworkGraph, SquareTerminal },
  props: {
    /** Centre node: the Jellybean mark, or a terminal (QEMU states). */
    mark: { type: String as PropType<'app' | 'terminal'>, default: 'app' },
    terminal: { type: String, required: true },
  },
})
</script>

<style scoped>
.empty-art {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: var(--space-4);
}
.empty-art__panel {
  width: 320px;
  height: 140px;
  border-radius: var(--radius-md);
}
.empty-art__icon {
  width: 34px;
  height: 34px;
  stroke-width: 1.75;
}
</style>
