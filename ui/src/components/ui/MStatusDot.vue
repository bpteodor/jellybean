<template>
  <span
    class="m-status-dot"
    :class="[`m-status-dot--${resolvedTone}`, { 'm-status-dot--pulse': pulse }]"
    :role="label ? 'img' : undefined"
    :aria-label="label || undefined"
    :aria-hidden="label ? undefined : 'true'"
  />
</template>

<script lang="ts">
import { defineComponent, type PropType } from 'vue'

export type DotTone = 'neutral' | 'success' | 'warning' | 'danger' | 'accent' | 'arm' | 'x86'
export type DotState = 'stopped' | 'starting' | 'running' | 'paused' | 'stopping' | 'crashed'

const STATE_TONE: Record<DotState, DotTone> = {
  stopped: 'neutral',
  starting: 'warning',
  running: 'success',
  paused: 'warning',
  stopping: 'warning',
  crashed: 'danger',
}

/** A coloured dot. Give `state` (a VM run state) or a raw `tone`; transitions pulse. */
export default defineComponent({
  name: 'MStatusDot',
  props: {
    state: { type: String as PropType<DotState>, default: undefined },
    tone: { type: String as PropType<DotTone>, default: 'neutral' },
    label: { type: String, default: '' },
  },
  computed: {
    resolvedTone(): DotTone {
      return this.state ? STATE_TONE[this.state] : this.tone
    },
    pulse(): boolean {
      return this.state === 'starting' || this.state === 'stopping'
    },
  },
})
</script>

<style scoped>
.m-status-dot {
  display: inline-block;
  flex: none;
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background-color: var(--ink-subtle);
}
.m-status-dot--success {
  background-color: var(--success);
}
.m-status-dot--warning {
  background-color: var(--warning);
}
.m-status-dot--danger {
  background-color: var(--primary);
}
.m-status-dot--accent {
  background-color: var(--accent);
}
.m-status-dot--arm {
  background-color: var(--accent-arm);
}
.m-status-dot--x86 {
  background-color: var(--accent-x86);
}
.m-status-dot--pulse {
  animation: m-dot-pulse 1.2s ease-in-out infinite;
}
@keyframes m-dot-pulse {
  50% {
    opacity: 0.35;
  }
}
</style>
