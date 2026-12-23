<template>
  <span
    class="os-icon"
    :class="`os-icon--${name}`"
    :style="{ width: `${size}px`, height: `${size}px` }"
    role="img"
    :aria-label="label"
  >
    <!-- Original marks, drawn on a 24×24 grid. -->
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <template v-if="name === 'linux'">
        <!-- A round little penguin. -->
        <path
          d="M12 3.2c-3 0-4.6 2.4-4.6 5.4 0 1.2.2 2.1-.6 3.4-1.2 1.9-2.3 3.6-2.3 5.6 0 2.4 2.7 3.6 7.5 3.6s7.5-1.2 7.5-3.6c0-2-1.1-3.7-2.3-5.6-.8-1.3-.6-2.2-.6-3.4 0-3-1.6-5.4-4.6-5.4z"
          fill="currentColor"
        />
        <path
          d="M12 10.4c-2.2 0-3.4 2.6-3.4 5.2 0 2.1 1.4 3.4 3.4 3.4s3.4-1.3 3.4-3.4c0-2.6-1.2-5.2-3.4-5.2z"
          fill="var(--os-icon-belly)"
        />
        <circle cx="10.4" cy="7.6" r="0.9" fill="var(--os-icon-belly)" />
        <circle cx="13.6" cy="7.6" r="0.9" fill="var(--os-icon-belly)" />
        <path d="M10.9 9.3h2.2l-1.1 1.4z" fill="var(--os-icon-beak)" />
      </template>
      <template v-else-if="name === 'windows'">
        <!-- An application window with a title bar and two panes. -->
        <rect x="3" y="4.5" width="18" height="15" rx="2.5" fill="currentColor" />
        <rect x="4.6" y="9" width="6.6" height="9" rx="1" fill="var(--os-icon-belly)" />
        <rect x="12.8" y="9" width="6.6" height="9" rx="1" fill="var(--os-icon-belly)" />
        <circle cx="5.9" cy="6.8" r="0.8" fill="var(--os-icon-belly)" />
        <circle cx="8.3" cy="6.8" r="0.8" fill="var(--os-icon-belly)" />
      </template>
      <template v-else-if="name === 'bsd'">
        <!-- A friendly horned head. -->
        <path d="M6.2 9.2 4.4 3.6l5 3.2zM17.8 9.2l1.8-5.6-5 3.2z" fill="currentColor" />
        <circle cx="12" cy="13" r="7.4" fill="currentColor" />
        <circle cx="9.4" cy="12" r="1.5" fill="var(--os-icon-belly)" />
        <circle cx="14.6" cy="12" r="1.5" fill="var(--os-icon-belly)" />
        <path
          d="M9.2 15.8c1.6 1.4 4 1.4 5.6 0"
          stroke="var(--os-icon-belly)"
          stroke-width="1.4"
          stroke-linecap="round"
          fill="none"
        />
      </template>
      <template v-else>
        <!-- A small computer screen on a stand. -->
        <rect x="3" y="4" width="18" height="12.5" rx="2.2" fill="currentColor" />
        <rect x="5" y="6" width="14" height="8.5" rx="1" fill="var(--os-icon-belly)" />
        <path
          d="M9 20h6M12 16.5V20"
          stroke="currentColor"
          stroke-width="1.8"
          stroke-linecap="round"
        />
      </template>
    </svg>
  </span>
</template>

<script lang="ts">
import { defineComponent, type PropType } from 'vue'
import type { OsKind } from '../../bindings'
import { OS_ICON_LABEL, osIconName, type OsIconName } from './osIcons'

/** A VM's OS mark in a rounded tile. Uses `icon` when it names a built-in mark, else `os`. */
export default defineComponent({
  name: 'OsIcon',
  props: {
    os: { type: String as PropType<OsKind>, default: 'other' },
    icon: { type: String as PropType<string | null>, default: null },
    size: { type: Number, default: 32 },
  },
  computed: {
    name(): OsIconName {
      return osIconName(this.os, this.icon)
    },
    label(): string {
      return OS_ICON_LABEL[this.name]
    },
  },
})
</script>

<style scoped>
.os-icon {
  --os-icon-belly: var(--os-generic-detail);
  --os-icon-beak: #f59e0b;
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  position: relative;
  overflow: hidden;
  /* A soft candy tile with a sugar-glass shine. */
  border-radius: 32%;
  background: var(--os-generic-bg);
  color: var(--os-generic-fg);
  box-shadow:
    inset 0 1px 0 rgb(255 255 255 / var(--tile-shine)),
    inset 0 -2px 4px rgb(0 0 0 / 6%);
}
.os-icon::after {
  content: '';
  position: absolute;
  top: 7%;
  left: 12%;
  width: 46%;
  height: 22%;
  border-radius: 50%;
  background: linear-gradient(
    to bottom,
    rgb(255 255 255 / var(--tile-shine)),
    rgb(255 255 255 / 0%)
  );
  transform: rotate(-14deg);
  pointer-events: none;
}
.os-icon svg {
  width: 72%;
  height: 72%;
}
.os-icon--linux {
  --os-icon-belly: var(--os-linux-detail);
  background: var(--os-linux-bg);
  color: var(--os-linux-fg);
}
.os-icon--windows {
  --os-icon-belly: var(--os-windows-detail);
  background: var(--os-windows-bg);
  color: var(--os-windows-fg);
}
.os-icon--bsd {
  --os-icon-belly: var(--os-bsd-detail);
  background: var(--os-bsd-bg);
  color: var(--os-bsd-fg);
}
</style>
