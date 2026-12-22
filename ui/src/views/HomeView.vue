<template>
  <section>
    <h1>Matryoshka</h1>
    <p class="muted">A virtual machine manager for QEMU. Your VMs will be listed here.</p>
    <p><router-link to="/library">Manage VMs (preview) →</router-link></p>
    <p><router-link to="/host">Check your host →</router-link></p>
  </section>
</template>

<script lang="ts">
import { defineComponent } from 'vue'

export default defineComponent({
  name: 'HomeView',
})
</script>

<style scoped>
.muted {
  color: var(--muted);
}
</style>
