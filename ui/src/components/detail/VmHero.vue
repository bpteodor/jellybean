<template>
  <MCard class="hero" padding="none" :class="`hero--${arch === 'aarch64' ? 'arm' : 'x86'}`">
    <!-- The screen: its latest thumbnail (opens the console), else the panel band art. -->
    <button
      v-if="thumb"
      type="button"
      class="hero__screen"
      :title="screenTitle"
      :aria-label="screenTitle"
      data-test="hero-screen"
      @click="$emit('console')"
    >
      <img
        :src="thumb"
        alt=""
        class="hero__screen-img"
        :class="{ 'hero__screen-img--old': !active }"
      />
    </button>
    <NetworkGraph v-else class="hero__thumb" :live="state === 'running'" data-test="hero-thumb">
      <OsIcon :os="os" :icon="icon" :size="40" bare />
    </NetworkGraph>
    <MTerminalLine
      v-if="!thumb"
      class="hero__terminal"
      panel
      live
      :comment="binary"
      :text="terminalText"
      data-test="hero-terminal"
    />
    <span v-if="state === 'paused'" class="hero__thumb-badge">Paused</span>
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
import NetworkGraph from '../art/NetworkGraph.vue'
import OsIcon from '../art/OsIcon.vue'
import { STATE_LABEL, isStoppedState } from '../../vmState'
import MButton from '../ui/MButton.vue'
import MCard from '../ui/MCard.vue'
import MStatusDot, { type DotState } from '../ui/MStatusDot.vue'
import MTerminalLine from '../ui/MTerminalLine.vue'

/** Top card of the VM page: screen area (OS art for now), name, state and the big power button. */
export default defineComponent({
  name: 'VmHero',
  components: {
    MButton,
    MTerminalLine,
    NetworkGraph,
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
    /** The latest screen thumbnail (data URL); the last one stays after a stop. */
    thumb: { type: String as PropType<string | null>, default: null },
  },
  emits: ['start', 'stop', 'pause', 'resume', 'reset', 'force-stop', 'settings', 'console'],
  computed: {
    active(): boolean {
      return !isStoppedState(this.state)
    },
    screenTitle(): string {
      return this.active ? `Open the console of ${this.name}` : `Last screen of ${this.name}`
    },
    binary(): string {
      return this.arch === 'aarch64' ? 'qemu-system-aarch64' : 'qemu-system-x86_64'
    },
    /** e.g. "running · native · hvf" (lowercase, as the terminal voice asks). */
    terminalText(): string {
      const parts = [STATE_LABEL[this.state].replace('…', '')]
      if (this.detail) parts.push(this.detail)
      return parts.join(' · ').toLowerCase()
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
  position: relative;
  overflow: hidden;
}
.hero__screen {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 100%;
  height: 280px;
  padding: 0;
  border: none;
  background: #000;
  cursor: pointer;
}
.hero__screen:focus-visible {
  outline: none;
  box-shadow: inset var(--focus-ring);
}
.hero__screen-img {
  max-width: 100%;
  max-height: 100%;
  object-fit: contain;
}
/* The last picture of a stopped VM. */
.hero__screen-img--old {
  opacity: 0.55;
  filter: grayscale(0.6);
}
.hero__thumb {
  aspect-ratio: 16 / 5;
  min-height: 160px;
  max-height: 220px;
  width: 100%;
}
.hero__terminal {
  position: absolute;
  left: var(--space-5);
  top: var(--space-4);
  pointer-events: none;
}
.hero__terminal :deep(.m-terminal__line) {
  font-size: var(--text-md);
  line-height: 20px;
}
.hero__thumb-badge {
  position: absolute;
  top: var(--space-4);
  right: var(--space-4);
  padding: 3px 10px;
  border-radius: var(--radius-full);
  background: var(--ochre);
  color: var(--on-ochre);
  font-family: var(--font-mono);
  font-size: var(--text-xs);
  font-weight: var(--weight-medium);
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
  width: 60px;
  height: 60px;
  border-radius: 50%;
  border: none;
  /* The view's one main action: signal red. */
  background-color: var(--primary);
  color: var(--on-primary);
  cursor: pointer;
  transition:
    transform var(--duration-fast) var(--ease),
    background-color var(--duration) var(--ease);
}
.hero__power:not(:disabled, .hero__power--stop):hover {
  background-color: var(--primary-hover);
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
  /* Stopping is the second solid action: inverse. */
  background-color: var(--inverse);
  color: var(--on-inverse);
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
