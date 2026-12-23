<template>
  <div
    class="vm-item"
    :class="{ 'vm-item--selected': selected, 'vm-item--broken': broken }"
    role="option"
    :aria-selected="selected"
    :title="broken ? (error ?? undefined) : thumb ? undefined : name"
    @mouseenter="onEnter"
    @mouseleave="onLeave"
  >
    <OsIcon :os="os" :icon="icon" :size="32" />
    <div class="vm-item__text">
      <span class="vm-item__name">{{ name }}</span>
      <span class="vm-item__meta">
        <template v-if="broken">
          <MBadge tone="danger">Can't open</MBadge>
        </template>
        <template v-else>
          <MBadge :tone="arch === 'aarch64' ? 'arm' : 'x86'" data-test="arch">{{
            archShort
          }}</MBadge>
          <span
            v-if="hovered && cpu !== null"
            class="vm-item__cpu"
            :title="`CPU ${Math.round(cpu)} % of the VM's cores`"
            data-test="cpu"
          >
            <span class="vm-item__cpu-bar"
              ><span class="vm-item__cpu-fill" :style="{ width: `${cpuWidth}%` }"
            /></span>
            <span class="vm-item__cpu-text">{{ Math.round(cpu) }} %</span>
          </span>
          <span v-else class="vm-item__state">{{ stateLabel }}</span>
        </template>
      </span>
    </div>
    <MStatusDot
      v-if="!broken"
      :state="state"
      :label="stateLabel"
      class="vm-item__dot"
      data-test="dot"
    />
    <Teleport to="body">
      <div
        v-if="preview && thumb"
        class="vm-item__preview"
        :style="{ left: `${preview.x}px`, top: `${preview.y}px` }"
        aria-hidden="true"
        data-test="vm-preview"
      >
        <img :src="thumb" alt="" />
        <span>{{ name }}</span>
      </div>
    </Teleport>
  </div>
</template>

<script lang="ts">
import { defineComponent, type PropType } from 'vue'
import type { Arch, OsKind } from '../../bindings'
import OsIcon from '../art/OsIcon.vue'
import MBadge from '../ui/MBadge.vue'
import MStatusDot, { type DotState } from '../ui/MStatusDot.vue'
import { STATE_LABEL } from '../../vmState'

/** How long the pointer rests on a row before its screen preview shows (ms). */
export const PREVIEW_DELAY = 400

/** One row of the sidebar VM list: OS mark, name, colour-coded arch badge, state and dot. */
export default defineComponent({
  name: 'VmListItem',
  components: { MBadge, MStatusDot, OsIcon },
  props: {
    name: { type: String, required: true },
    arch: { type: String as PropType<Arch>, default: 'x86_64' },
    os: { type: String as PropType<OsKind>, default: 'other' },
    icon: { type: String as PropType<string | null>, default: null },
    state: { type: String as PropType<DotState>, default: 'stopped' },
    selected: { type: Boolean, default: false },
    /** Set for a bundle that could not be read; the message is the row's tooltip. */
    error: { type: String as PropType<string | null>, default: null },
    /** The VM's latest screen thumbnail, shown on hover. */
    thumb: { type: String as PropType<string | null>, default: null },
    /** CPU use in percent of the VM's cores while it runs; shown on hover. */
    cpu: { type: Number as PropType<number | null>, default: null },
  },
  data() {
    return {
      preview: null as { x: number; y: number } | null,
      hovered: false,
      hoverTimer: undefined as ReturnType<typeof setTimeout> | undefined,
    }
  },
  computed: {
    broken(): boolean {
      return this.error !== null
    },
    archShort(): string {
      return this.arch === 'aarch64' ? 'ARM' : 'x86'
    },
    stateLabel(): string {
      return STATE_LABEL[this.state]
    },
    cpuWidth(): number {
      return Math.min(100, Math.max(0, this.cpu ?? 0))
    },
  },
  beforeUnmount() {
    clearTimeout(this.hoverTimer)
  },
  methods: {
    /** After a short hover, the thumbnail appears beside the row. */
    onEnter(event: MouseEvent) {
      this.hovered = true
      if (!this.thumb) return
      const r = (event.currentTarget as HTMLElement).getBoundingClientRect()
      clearTimeout(this.hoverTimer)
      this.hoverTimer = setTimeout(() => {
        this.preview = { x: r.right + 8, y: Math.max(8, r.top - 40) }
      }, PREVIEW_DELAY)
    },
    onLeave() {
      this.hovered = false
      clearTimeout(this.hoverTimer)
      this.preview = null
    },
  },
})
</script>

<style scoped>
.vm-item__preview {
  position: fixed;
  z-index: 50;
  display: flex;
  flex-direction: column;
  gap: 4px;
  width: 240px;
  padding: 6px;
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  background: var(--surface-raised);
  box-shadow: var(--shadow-lg);
  pointer-events: none;
}
.vm-item__preview img {
  width: 100%;
  border-radius: 4px;
  background: #000;
}
.vm-item__preview span {
  overflow: hidden;
  font-size: var(--text-sm);
  text-overflow: ellipsis;
  white-space: nowrap;
}
.vm-item {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  padding: 6px var(--space-2);
  border-radius: var(--radius-md);
  cursor: default;
  transition: background var(--duration-fast) var(--ease);
}
.vm-item:hover {
  background: var(--surface-hover);
}
.vm-item--selected,
.vm-item--selected:hover {
  background: var(--panel-active);
  /* Active accent in signal red. */
  box-shadow: inset 2px 0 0 var(--primary);
}
.vm-item--broken {
  opacity: 0.75;
}
.vm-item__text {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
  flex: 1;
}
.vm-item__name {
  font-size: var(--text-base);
  font-weight: var(--weight-medium);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.vm-item--selected .vm-item__name {
  font-weight: var(--weight-semibold);
}
.vm-item__meta {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  min-width: 0;
}
.vm-item__meta :deep(.m-badge) {
  height: 16px;
  padding: 0 6px;
  font-size: 10px;
}
.vm-item__state {
  font-size: var(--text-xs);
  color: var(--text-muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.vm-item__cpu {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
  flex: 1;
}
.vm-item__cpu-bar {
  overflow: hidden;
  width: 48px;
  height: 4px;
  flex: none;
  border-radius: 2px;
  background: var(--border);
}
.vm-item__cpu-fill {
  display: block;
  height: 100%;
  background: var(--accent);
  transition: width var(--duration-fast) var(--ease);
}
.vm-item__cpu-text {
  color: var(--text-muted);
  font-size: var(--text-xs);
  font-variant-numeric: tabular-nums;
}
.vm-item__dot {
  margin-right: var(--space-1);
}
</style>
