<template>
  <div class="vm-screen" data-test="vm-screen">
    <template v-if="thumb">
      <button
        type="button"
        class="vm-screen__picture"
        :title="screenTitle"
        :aria-label="screenTitle"
        data-test="screen-picture"
        @click="$emit('console')"
      >
        <img
          :src="thumb"
          alt=""
          class="vm-screen__img"
          :class="{ 'vm-screen__img--old': !active }"
        />
        <span v-if="state === 'paused'" class="vm-screen__badge">Paused</span>
      </button>
      <p class="vm-screen__caption">
        <span>{{ caption }}</span>
        <MButton size="sm" data-test="screen-open-console" @click="$emit('console')">
          <template #icon><Monitor /></template>
          Open Console
        </MButton>
      </p>
    </template>
    <MEmptyState
      v-else
      compact
      :title="emptyTitle"
      :description="emptyText"
      data-test="screen-empty"
    >
      <template v-if="vnc" #actions>
        <MButton size="sm" data-test="screen-open-console" @click="$emit('console')">
          <template #icon><Monitor /></template>
          Open Console
        </MButton>
      </template>
    </MEmptyState>
  </div>
</template>

<script lang="ts">
import { defineComponent, type PropType } from 'vue'
import { Monitor } from 'lucide-vue-next'
import { isStoppedState } from '../../vmState'
import MButton from '../ui/MButton.vue'
import MEmptyState from '../ui/MEmptyState.vue'
import type { DotState } from '../ui/MStatusDot.vue'

/** The Screen tab: the latest picture of the VM's screen; clicking it opens the console. */
export default defineComponent({
  name: 'VmScreen',
  components: { MButton, MEmptyState, Monitor },
  props: {
    name: { type: String, required: true },
    state: { type: String as PropType<DotState>, required: true },
    /** The latest screen thumbnail (data URL); the last one stays after a stop. */
    thumb: { type: String as PropType<string | null>, default: null },
    /** The VM serves a screen (`[display] vnc`); off = headless. */
    vnc: { type: Boolean, default: true },
  },
  emits: ['console'],
  computed: {
    active(): boolean {
      return !isStoppedState(this.state)
    },
    screenTitle(): string {
      return this.active ? `Open the console of ${this.name}` : `Last screen of ${this.name}`
    },
    caption(): string {
      return this.active
        ? 'Updated every few seconds. Click the picture to use the VM.'
        : 'The last picture before the VM stopped.'
    },
    emptyTitle(): string {
      if (!this.vnc) return 'No screen'
      return this.active ? 'Waiting for the screen…' : 'No picture yet'
    },
    emptyText(): string {
      if (!this.vnc)
        return `${this.name} runs headless. Turn on "Screen over VNC" in Settings → Display to get one.`
      return this.active
        ? 'The first picture shows up a few seconds after the VM starts.'
        : `Start ${this.name} and its screen shows up here.`
    },
  },
})
</script>

<style scoped>
.vm-screen {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}
.vm-screen__picture {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  width: 100%;
  aspect-ratio: 16 / 10;
  max-height: 520px;
  padding: 0;
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
  background: #000;
  overflow: hidden;
  cursor: pointer;
}
.vm-screen__picture:focus-visible {
  outline: none;
  box-shadow: var(--focus-ring);
}
.vm-screen__img {
  max-width: 100%;
  max-height: 100%;
  object-fit: contain;
}
/* The last picture of a stopped VM. */
.vm-screen__img--old {
  opacity: 0.55;
  filter: grayscale(0.6);
}
.vm-screen__badge {
  position: absolute;
  top: var(--space-3);
  right: var(--space-3);
  padding: 3px 10px;
  border-radius: var(--radius-full);
  background: var(--ochre);
  color: var(--on-ochre);
  font-family: var(--font-mono);
  font-size: var(--text-xs);
  font-weight: var(--weight-medium);
}
.vm-screen__caption {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  margin: 0;
  color: var(--text-muted);
  font-size: var(--text-sm);
}
</style>
