<template>
  <div class="network" :class="{ 'network--live': live }">
    <svg
      class="network__graph"
      viewBox="0 0 640 200"
      preserveAspectRatio="xMidYMid slice"
      aria-hidden="true"
      focusable="false"
    >
      <defs>
        <pattern :id="ids.dots" width="28" height="28" patternUnits="userSpaceOnUse">
          <circle cx="14" cy="14" r="1.2" class="network__dot" />
        </pattern>
        <radialGradient :id="ids.glow">
          <stop offset="0" stop-color="var(--primary)" stop-opacity="0.45" />
          <stop offset="1" stop-color="var(--primary)" stop-opacity="0" />
        </radialGradient>
      </defs>
      <rect width="640" height="200" :fill="`url(#${ids.dots})`" />
      <circle cx="320" cy="100" r="130" :fill="`url(#${ids.glow})`" />

      <line
        v-for="([a, b], i) in edges"
        :key="`e${i}`"
        :x1="nodes[a]![0]"
        :y1="nodes[a]![1]"
        :x2="nodes[b]![0]"
        :y2="nodes[b]![1]"
        class="network__edge"
      />
      <polyline v-if="live" :points="livePoints" class="network__live" data-test="live-path" />
      <circle
        v-for="(n, i) in nodes"
        v-show="i !== 0"
        :key="`n${i}`"
        :cx="n[0]"
        :cy="n[1]"
        r="4.5"
        class="network__node"
        :class="{ 'network__node--live': live && livePath.includes(i) }"
      />

      <!-- The central node: a glow disc ringed in signal red (100 / 35 / 15 %). -->
      <circle cx="320" cy="100" r="58" class="network__ring" opacity="0.15" />
      <circle cx="320" cy="100" r="49" class="network__ring" opacity="0.35" />
      <circle cx="320" cy="100" r="40" class="network__core" />
    </svg>
    <div class="network__center"><slot /></div>
  </div>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { uid } from '../ui/uid'

/** Node positions (index 0 = the centre) on the 640 × 200 grid; the top-left stays clear for text. */
const NODES: [number, number][] = [
  [320, 100],
  [46, 104],
  [196, 182],
  [228, 94],
  [430, 150],
  [492, 52],
  [584, 128],
  [40, 176],
  [612, 34],
  [128, 142],
  [540, 182],
]
const EDGES: [number, number][] = [
  [1, 9],
  [9, 3],
  [3, 0],
  [2, 9],
  [2, 0],
  [7, 2],
  [0, 5],
  [0, 4],
  [5, 8],
  [5, 6],
  [4, 10],
  [6, 10],
  [1, 3],
]
/** The dashed "live" path while a VM runs: left edge → centre → right edge. */
const LIVE_PATH = [1, 9, 3, 0, 5, 6]

/**
 * The design system's panel image: a dot grid, straight edges between nodes, idle nodes outlined,
 * and — when `live` — a dashed coral path with filled nodes. The default slot is the centre node.
 * Decorative; place it on the near-black panel ground.
 */
export default defineComponent({
  name: 'NetworkGraph',
  props: {
    live: { type: Boolean, default: false },
  },
  data() {
    return {
      ids: { dots: uid('dots'), glow: uid('glow') },
      nodes: NODES,
      edges: EDGES,
      livePath: LIVE_PATH,
    }
  },
  computed: {
    livePoints(): string {
      return LIVE_PATH.map((i) => NODES[i]!.join(',')).join(' ')
    },
  },
})
</script>

<style scoped>
.network {
  position: relative;
  overflow: hidden;
  background: var(--panel);
}
.network__graph {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
}
.network__dot {
  fill: var(--panel-line);
}
.network__edge {
  stroke: var(--panel-line);
  stroke-width: 1;
}
.network__live {
  fill: none;
  stroke: var(--highlight);
  stroke-width: 1.5;
  stroke-dasharray: 5 5;
  animation: network-flow 1.6s linear infinite;
}
.network__node {
  fill: var(--panel);
  stroke: var(--panel-node);
  stroke-width: 1.5;
}
.network__node--live {
  fill: var(--highlight);
  stroke: var(--highlight);
}
.network__ring {
  fill: none;
  stroke: var(--primary);
  stroke-width: 1.5;
}
.network__core {
  fill: var(--panel-glow);
  stroke: var(--primary);
  stroke-width: 2;
}
.network__center {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  color: var(--panel-heading);
}
@keyframes network-flow {
  to {
    stroke-dashoffset: -20;
  }
}
@media (prefers-reduced-motion: reduce) {
  .network__live {
    animation: none;
  }
}
</style>
