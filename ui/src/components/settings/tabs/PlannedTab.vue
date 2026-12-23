<template>
  <div class="tab">
    <p class="tab__empty">{{ text }}</p>
  </div>
</template>

<script lang="ts">
import { defineComponent } from 'vue'

/** A tab whose settings aren't editable here yet. */
export default defineComponent({
  name: 'PlannedTab',
  props: {
    text: { type: String, required: true },
  },
})
</script>

<style src="./tab.css" scoped></style>
