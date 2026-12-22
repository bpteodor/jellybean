<template>
  <div
    class="vm-item"
    :class="{ 'vm-item--selected': selected, 'vm-item--broken': broken }"
    role="option"
    :aria-selected="selected"
    :title="broken ? (error ?? undefined) : name"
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
          <span class="vm-item__state">{{ stateLabel }}</span>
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
  </div>
</template>

<script lang="ts">
import { defineComponent, type PropType } from 'vue'
import type { Arch, OsKind } from '../../bindings'
import OsIcon from '../art/OsIcon.vue'
import MBadge from '../ui/MBadge.vue'
import MStatusDot, { type DotState } from '../ui/MStatusDot.vue'

export const STATE_LABEL: Record<DotState, string> = {
  stopped: 'Stopped',
  starting: 'Starting…',
  running: 'Running',
  paused: 'Paused',
  stopping: 'Shutting down…',
  crashed: 'Crashed',
}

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
  },
})
</script>

<style scoped>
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
  background: var(--surface-active);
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
.vm-item__dot {
  margin-right: var(--space-1);
}
</style>
