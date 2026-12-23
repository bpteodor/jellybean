<template>
  <svg
    class="candy-jar"
    viewBox="0 0 240 200"
    :width="width"
    :height="Math.round((width * 200) / 240)"
    aria-hidden="true"
    focusable="false"
  >
    <defs>
      <clipPath :id="clipId">
        <rect x="62" y="64" width="116" height="120" rx="24" />
      </clipPath>
    </defs>
    <ellipse cx="120" cy="190" rx="78" ry="6" class="candy-jar__shadow" />

    <!-- The beans inside, clipped to the glass. -->
    <g :clip-path="`url(#${clipId})`">
      <JellyBean
        v-for="(bean, index) in inside"
        :key="index"
        :x="bean[0]"
        :y="bean[1]"
        :rotate="bean[2]"
        :scale="0.62"
        :color="candy[index % candy.length]"
      />
    </g>

    <!-- Glass: body, neck and a shine. -->
    <rect x="60" y="62" width="120" height="124" rx="26" class="candy-jar__glass" />
    <rect x="74" y="50" width="92" height="16" rx="6" class="candy-jar__glass" />
    <rect x="70" y="78" width="8" height="70" rx="4" class="candy-jar__shine" />
    <rect x="70" y="154" width="8" height="12" rx="4" class="candy-jar__shine" />

    <!-- Lid: on the jar when closed, set aside (and a bean on its way in) when open. -->
    <g v-if="open">
      <g transform="translate(196 176) rotate(-14)">
        <rect x="-26" y="-9" width="52" height="16" rx="7" class="candy-jar__lid" />
      </g>
      <JellyBean :x="122" :y="26" :rotate="-28" :scale="0.7" color="var(--candy-berry)" />
      <path d="M100 18q-6 6-2 13M144 14q6 6 3 13" class="candy-jar__motion" />
    </g>
    <rect v-else x="68" y="36" width="104" height="18" rx="8" class="candy-jar__lid" />
  </svg>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { uid } from '../ui/uid'
import { CANDY } from './bean'
import JellyBean from './JellyBean.vue'

/** Bean positions inside the jar: [x, y, rotation]. */
const INSIDE: [number, number, number][] = [
  [80, 176, 10],
  [106, 178, -12],
  [134, 177, 18],
  [160, 175, -20],
  [92, 163, -30],
  [120, 164, 24],
  [148, 162, -6],
  [78, 150, 40],
  [106, 150, -4],
  [134, 149, 30],
  [162, 151, -36],
  [120, 137, -16],
]

/** A glass jar of jellybeans for empty states. `open`: lid off, a bean dropping in. */
export default defineComponent({
  name: 'CandyJar',
  components: { JellyBean },
  props: {
    width: { type: Number, default: 220 },
    open: { type: Boolean, default: true },
  },
  data() {
    return { clipId: uid('jar'), inside: INSIDE, candy: CANDY }
  },
})
</script>

<style scoped>
.candy-jar {
  display: block;
  overflow: visible;
}
.candy-jar__shadow {
  fill: var(--text);
  opacity: 0.07;
}
.candy-jar__glass {
  fill: var(--accent-soft);
  fill-opacity: 0.35;
  stroke: var(--border-strong);
  stroke-width: 2.5;
}
.candy-jar__shine {
  fill: #fff;
  opacity: 0.55;
}
.candy-jar__lid {
  fill: var(--candy-berry);
  stroke: rgb(0 0 0 / 10%);
  stroke-width: 1;
}
.candy-jar__motion {
  fill: none;
  stroke: var(--text-faint);
  stroke-width: 2;
  stroke-linecap: round;
}
</style>
