<template>
  <div
    class="resizer"
    :class="{ 'resizer--active': dragging }"
    role="separator"
    aria-orientation="vertical"
    aria-label="Resize sidebar"
    :aria-valuenow="width"
    :aria-valuemin="min"
    :aria-valuemax="max"
    tabindex="0"
    @pointerdown="onPointerDown"
    @keydown="onKeydown"
    @dblclick="$emit('update:width', defaultWidth)"
  />
</template>

<script lang="ts">
import { defineComponent } from 'vue'

/** Drag handle on the sidebar's right edge. Arrow keys resize by 16 px; double-click resets. */
export default defineComponent({
  name: 'SidebarResizer',
  props: {
    width: { type: Number, required: true },
    min: { type: Number, required: true },
    max: { type: Number, required: true },
    defaultWidth: { type: Number, required: true },
  },
  emits: {
    'update:width': (value: number) => Number.isFinite(value),
  },
  data() {
    return { dragging: false, startX: 0, startWidth: 0 }
  },
  beforeUnmount() {
    this.stop()
  },
  methods: {
    onPointerDown(event: PointerEvent) {
      if (event.button !== 0) return
      event.preventDefault()
      this.dragging = true
      this.startX = event.clientX
      this.startWidth = this.width
      window.addEventListener('pointermove', this.onPointerMove)
      window.addEventListener('pointerup', this.stop)
      document.body.style.cursor = 'col-resize'
    },
    onPointerMove(event: PointerEvent) {
      this.$emit('update:width', this.startWidth + event.clientX - this.startX)
    },
    stop() {
      if (!this.dragging) return
      this.dragging = false
      window.removeEventListener('pointermove', this.onPointerMove)
      window.removeEventListener('pointerup', this.stop)
      document.body.style.cursor = ''
    },
    onKeydown(event: KeyboardEvent) {
      const step = event.shiftKey ? 48 : 16
      if (event.key === 'ArrowLeft') this.$emit('update:width', this.width - step)
      else if (event.key === 'ArrowRight') this.$emit('update:width', this.width + step)
      else return
      event.preventDefault()
    },
  },
})
</script>

<style scoped>
.resizer {
  position: absolute;
  top: 0;
  right: -3px;
  bottom: 0;
  width: 6px;
  cursor: col-resize;
  z-index: 2;
}
.resizer::after {
  content: '';
  position: absolute;
  top: 0;
  bottom: 0;
  left: 2px;
  width: 2px;
  background: transparent;
  transition: background var(--duration-fast) var(--ease);
}
.resizer:hover::after,
.resizer--active::after,
.resizer:focus-visible::after {
  background: var(--accent);
}
.resizer:focus-visible {
  outline: none;
}
</style>
