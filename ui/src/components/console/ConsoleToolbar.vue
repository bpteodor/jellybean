<template>
  <div class="console-toolbar" role="toolbar" aria-label="Console">
    <div class="console-toolbar__group" role="group" aria-label="Scaling">
      <MIconButton
        label="Fit to window"
        size="sm"
        toggle
        :active="scale === 'fit'"
        data-test="scale-fit"
        @click="setScale('fit')"
      >
        <Shrink :size="16" />
      </MIconButton>
      <MIconButton
        label="Actual size (1:1)"
        size="sm"
        toggle
        :active="scale === 'actual'"
        data-test="scale-actual"
        @click="setScale('actual')"
      >
        <span class="console-toolbar__text">1:1</span>
      </MIconButton>
      <MIconButton
        :label="fullscreen ? 'Exit full screen' : 'Full screen'"
        size="sm"
        toggle
        :active="fullscreen"
        data-test="fullscreen"
        @click="toggleFullscreen"
      >
        <Minimize v-if="fullscreen" :size="16" />
        <Maximize v-else :size="16" />
      </MIconButton>
    </div>
  </div>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapActions, mapState } from 'pinia'
import { Maximize, Minimize, Shrink } from 'lucide-vue-next'
import MIconButton from '../ui/MIconButton.vue'
import { useConsoleStore } from '../../stores/console'

/** The console window's controls, on its title bar. */
export default defineComponent({
  name: 'ConsoleToolbar',
  components: { MIconButton, Maximize, Minimize, Shrink },
  computed: {
    ...mapState(useConsoleStore, ['scale', 'fullscreen']),
  },
  methods: {
    ...mapActions(useConsoleStore, ['setScale', 'setFullscreen']),
    toggleFullscreen() {
      this.setFullscreen(!this.fullscreen)
    },
  },
})
</script>

<style scoped>
.console-toolbar {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}
.console-toolbar__group {
  display: flex;
  align-items: center;
  gap: 2px;
}
/* Icon buttons on the tinted bar take its text colour. */
.console-toolbar :deep(.m-icon-button) {
  color: inherit;
  opacity: 0.8;
}
.console-toolbar :deep(.m-icon-button:not(:disabled):hover),
.console-toolbar :deep(.m-icon-button--active) {
  background: rgb(255 255 255 / 18%);
  color: inherit;
  opacity: 1;
}
.console-toolbar__text {
  font-size: var(--text-xs);
  font-weight: 600;
}
</style>
