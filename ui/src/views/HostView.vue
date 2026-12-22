<template>
  <section>
    <h1>Host</h1>
    <p class="muted">Host detection arrives in M0.3.</p>
  </section>
</template>

<script lang="ts">
import { defineComponent } from 'vue'

export default defineComponent({
  name: 'HostView',
})
</script>

<style scoped>
.muted {
  color: var(--muted);
}
</style>
