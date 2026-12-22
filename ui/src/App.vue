<template>
  <div class="app">
    <main class="content">
      <h1>{{ title }}</h1>
      <p class="muted">A virtual machine manager for QEMU.</p>
    </main>
  </div>
</template>

<script lang="ts">
import { defineComponent } from 'vue'

export default defineComponent({
  name: 'App',
  data() {
    return { title: 'Matryoshka' }
  },
})
</script>

<style scoped>
.app { display: flex; flex-direction: column; height: 100%; }
.content { flex: 1; padding: 24px 32px; overflow: auto; }
.muted { color: var(--muted); }
</style>
