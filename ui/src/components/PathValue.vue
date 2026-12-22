<template>
  <code v-if="path">{{ path }}</code>
  <span v-else class="missing">not found</span>
</template>

<script lang="ts">
import { defineComponent, type PropType } from 'vue'

/** Shows a file path, or "not found" when there is none. */
export default defineComponent({
  name: 'PathValue',
  props: {
    path: { type: String as PropType<string | null>, default: null },
  },
})
</script>

<style scoped>
.missing {
  color: var(--warn);
}
</style>
