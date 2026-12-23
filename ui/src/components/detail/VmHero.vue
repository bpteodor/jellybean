<template>
  <MCard class="hero" padding="none" :class="`hero--${arch === 'aarch64' ? 'arm' : 'x86'}`">
    <div class="hero__thumb" data-test="hero-thumb">
      <!-- Placeholder art until the live screen thumbnail arrives with the console (M5). -->
      <BeanScatter :offset="beanOffset" />
      <OsIcon :os="os" :icon="icon" :size="88" />
      <span v-if="state === 'paused'" class="hero__thumb-badge">Paused</span>
    </div>
    <div class="hero__body">
      <div class="hero__text">
        <h1 class="hero__name">{{ name }}</h1>
        <p class="hero__state" data-test="hero-state">
          <MStatusDot :state="state" />
          {{ stateLabel }}
          <span v-if="detail" class="hero__detail">· {{ detail }}</span>
        </p>
        <div class="hero__secondary">
          <MButton
            v-if="state === 'running'"
            size="sm"
            variant="ghost"
            data-test="hero-pause"
            :disabled="busy"
            @click="$emit('pause')"
          >
            <template #icon><Pause /></template>
            Pause
          </MButton>
          <MButton
            v-if="state === 'paused'"
            size="sm"
            variant="ghost"
            data-test="hero-resume"
            :disabled="busy"
            @click="$emit('resume')"
          >
            <template #icon><Play /></template>
            Resume
          </MButton>
          <MButton
            v-if="state === 'running'"
            size="sm"
            variant="ghost"
            data-test="hero-reset"
            :disabled="busy"
            @click="$emit('reset')"
          >
            <template #icon><RotateCcw /></template>
            Reset
          </MButton>
          <MButton
            v-if="!canForceStop"
            size="sm"
            variant="ghost"
            data-test="hero-settings"
            @click="$emit('settings')"
          >
            <template #icon><SlidersHorizontal /></template>
            Settings
          </MButton>
          <MButton
            v-if="canForceStop"
            size="sm"
            :variant="forceStopSuggested ? 'danger' : 'ghost'"
            data-test="hero-force-stop"
            @click="$emit('force-stop')"
          >
            <template #icon><Zap /></template>
            Force stop
          </MButton>
        </div>
      </div>
      <button
        type="button"
        class="hero__power"
        :class="{ 'hero__power--stop': showStop, 'hero__power--busy': transitioning || busy }"
        :disabled="transitioning || busy || state === 'stopping'"
        :aria-label="powerLabel"
        :title="powerLabel"
        data-test="hero-power"
        @click="showStop ? $emit('stop') : $emit('start')"
      >
        <span v-if="transitioning || busy" class="hero__spinner" aria-hidden="true" />
        <Square v-else-if="showStop" aria-hidden="true" />
        <Play v-else class="hero__play" aria-hidden="true" />
      </button>
    </div>
  </MCard>
</template>

<script lang="ts">
import { defineComponent, type PropType } from 'vue'
import { Pause, Play, RotateCcw, SlidersHorizontal, Square, Zap } from 'lucide-vue-next'
import type { Arch, OsKind } from '../../bindings'
import BeanScatter from '../art/BeanScatter.vue'
import OsIcon from '../art/OsIcon.vue'
import { STATE_LABEL } from '../../vmState'
import MButton from '../ui/MButton.vue'
import MCard from '../ui/MCard.vue'
import MStatusDot, { type DotState } from '../ui/MStatusDot.vue'

/** Top card of the VM page: screen area (OS art for now), name, state and the big power button. */
export default defineComponent({
  name: 'VmHero',
  components: {
    BeanScatter,
    MButton,
    MCard,
    MStatusDot,
    OsIcon,
    Pause,
    Play,
    RotateCcw,
    SlidersHorizontal,
    Square,
    Zap,
  },
  props: {
    name: { type: String, required: true },
    arch: { type: String as PropType<Arch>, required: true },
    os: { type: String as PropType<OsKind>, default: 'other' },
    icon: { type: String as PropType<string | null>, default: null },
    state: { type: String as PropType<DotState>, required: true },
    /** Extra text after the state, e.g. "Native · HVF". */
    detail: { type: String, default: '' },
    /** A command is in flight. */
    busy: { type: Boolean, default: false },
    /** The last shutdown timed out: highlight Force stop. */
    forceStopSuggested: { type: Boolean, default: false },
  },
  emits: ['start', 'stop', 'pause', 'resume', 'reset', 'force-stop', 'settings'],
  computed: {
    /** Each VM gets its own mix of bean colours, derived from its name. */
    beanOffset(): number {
      let h = 0
      for (const ch of this.name) h = (h * 31 + ch.charCodeAt(0)) % 997
      return h
    },
    stateLabel(): string {
      return STATE_LABEL[this.state]
    },
    showStop(): boolean {
      return this.state === 'running' || this.state === 'paused' || this.state === 'stopping'
    },
    transitioning(): boolean {
      return this.state === 'starting' || this.state === 'stopping'
    },
    canForceStop(): boolean {
      return this.state !== 'stopped' && this.state !== 'crashed'
    },
    powerLabel(): string {
      if (this.state === 'starting') return 'Starting…'
      if (this.state === 'stopping') return 'Shutting down…'
      return this.showStop ? `Shut down ${this.name}` : `Start ${this.name}`
    },
  },
})
</script>

<style scoped>
.hero {
  --hero-accent: var(--accent-x86);
  --hero-soft: var(--accent-x86-soft);
  overflow: hidden;
}
.hero--arm {
  --hero-accent: var(--accent-arm);
  --hero-soft: var(--accent-arm-soft);
}
.hero__thumb {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  aspect-ratio: 16 / 5;
  min-height: 150px;
  max-height: 220px;
  width: 100%;
  background:
    radial-gradient(circle at 30% 20%, var(--hero-soft), transparent 60%),
    linear-gradient(160deg, var(--surface-sunken), var(--surface));
  border-bottom: 1px solid var(--border);
}
.hero__thumb :deep(.os-icon) {
  position: relative;
  box-shadow: var(--shadow-md);
}
.hero__thumb-badge {
  position: absolute;
  top: var(--space-3);
  right: var(--space-3);
  padding: 2px var(--space-2);
  border-radius: var(--radius-full);
  background: var(--warning-soft);
  color: var(--warning);
  font-size: var(--text-xs);
  font-weight: var(--weight-semibold);
}
.hero__body {
  display: flex;
  align-items: center;
  gap: var(--space-4);
  padding: var(--space-4) var(--space-5);
}
.hero__text {
  flex: 1;
  min-width: 0;
}
.hero__name {
  margin: 0;
  font-family: var(--font-display);
  font-size: var(--text-2xl);
  font-weight: var(--weight-bold);
  line-height: var(--leading-tight);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.hero__state {
  display: flex;
  align-items: center;
  gap: 6px;
  margin: var(--space-1) 0 0;
  color: var(--text-muted);
  font-size: var(--text-base);
}
.hero__detail {
  color: var(--text-faint);
}
.hero__secondary {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-1);
  margin-top: var(--space-2);
  margin-left: calc(var(--space-2) * -1);
  min-height: 26px;
}
.hero__power {
  display: flex;
  align-items: center;
  justify-content: center;
  flex: none;
  width: 64px;
  height: 64px;
  border-radius: 50%;
  border: none;
  background-color: var(--hero-accent);
  /* A round candy: a shine at the top left and a darker bottom. */
  background-image:
    radial-gradient(ellipse 38% 24% at 36% 24%, rgb(255 255 255 / 45%), rgb(255 255 255 / 0%)),
    linear-gradient(to bottom, rgb(255 255 255 / 0%) 55%, rgb(0 0 0 / 14%));
  color: #fff;
  box-shadow:
    inset 0 -2px 4px rgb(0 0 0 / 12%),
    var(--shadow-md);
  cursor: pointer;
  transition:
    transform var(--duration-fast) var(--ease),
    background-color var(--duration) var(--ease);
}
.hero__power:not(:disabled):hover {
  transform: scale(1.05);
}
.hero__power:not(:disabled):active {
  transform: scale(0.97);
}
.hero__power:focus-visible {
  outline: none;
  box-shadow: var(--focus-ring);
}
.hero__power--stop {
  background-color: var(--n-800);
  color: var(--n-0);
}
.hero__power:disabled {
  cursor: default;
  opacity: 0.85;
}
.hero__power svg {
  width: 26px;
  height: 26px;
}
.hero__play {
  margin-left: 4px;
  fill: currentcolor;
}
.hero__power--stop svg {
  width: 22px;
  height: 22px;
  fill: currentcolor;
}
.hero__spinner {
  width: 24px;
  height: 24px;
  border-radius: 50%;
  border: 3px solid currentcolor;
  border-right-color: transparent;
  animation: hero-spin 0.8s linear infinite;
}
@keyframes hero-spin {
  to {
    transform: rotate(360deg);
  }
}
</style>
