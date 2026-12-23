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
/* A tiny jellybean: a tilted, slightly kidney-shaped oval with a shine. */
.m-status-dot {
  display: inline-block;
  flex: none;
  width: 11px;
  height: 8px;
  border-radius: 55% 45% 50% 50% / 60% 55% 45% 40%;
  transform: rotate(-20deg);
  background-color: var(--n-400);
  background-image: radial-gradient(
    ellipse 40% 32% at 34% 30%,
    var(--gloss) 0 55%,
    transparent 100%
  );
}
.m-status-dot--success {
  background-color: var(--success);
}
.m-status-dot--warning {
  background-color: var(--warning);
}
.m-status-dot--danger {
  background-color: var(--danger);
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
