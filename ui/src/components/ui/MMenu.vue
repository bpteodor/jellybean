<template>
  <Teleport to="body">
    <div v-if="open" class="m-menu__catcher" @mousedown="close" @contextmenu.prevent="close" />
    <div
      v-if="open"
      ref="menu"
      v-bind="$attrs"
      class="m-menu"
      role="menu"
      :aria-label="ariaLabel"
      :style="{ left: `${pos.x}px`, top: `${pos.y}px` }"
      tabindex="-1"
      @keydown="onKeydown"
    >
      <template v-for="(item, index) in items" :key="item.separator ? `sep-${index}` : item.id">
        <div v-if="item.separator" class="m-menu__sep" role="separator" />
        <button
          v-else
          type="button"
          class="m-menu__item"
          :class="{ 'm-menu__item--danger': item.danger }"
          :role="item.checked === undefined ? 'menuitem' : 'menuitemradio'"
          :aria-checked="item.checked === undefined ? undefined : item.checked"
          :disabled="item.disabled"
          :data-test="`menu-${item.id}`"
          @click="choose(item)"
          @mouseenter="($event.currentTarget as HTMLElement).focus()"
        >
          <span class="m-menu__check" aria-hidden="true">{{ item.checked ? '✓' : '' }}</span>
          <span class="m-menu__label">{{ item.label }}</span>
          <span v-if="item.shortcut" class="m-menu__shortcut">{{ item.shortcut }}</span>
        </button>
      </template>
    </div>
  </Teleport>
</template>

<script lang="ts">
import { defineComponent, type PropType } from 'vue'

export interface MenuItem {
  id: string
  label?: string
  disabled?: boolean
  danger?: boolean
  /** true/false shows the item as a radio choice. */
  checked?: boolean
  shortcut?: string
  separator?: boolean
}

/**
 * Popup menu at a point (`x`, `y` in viewport pixels), kept inside the window. Arrow keys move,
 * Enter picks, Esc or a click outside closes. Emits `select` with the item id, then `close`.
 */
export default defineComponent({
  name: 'MMenu',
  // The root is a Teleport: attributes (data-test, class) go on the menu element instead.
  inheritAttrs: false,
  props: {
    open: { type: Boolean, required: true },
    items: { type: Array as PropType<MenuItem[]>, required: true },
    x: { type: Number, default: 0 },
    y: { type: Number, default: 0 },
    ariaLabel: { type: String, default: undefined },
  },
  emits: {
    select: (id: string) => typeof id === 'string',
    close: () => true,
  },
  data() {
    return { pos: { x: this.x, y: this.y }, returnFocus: null as HTMLElement | null }
  },
  watch: {
    open: {
      immediate: true,
      handler(open: boolean) {
        if (open) {
          this.returnFocus = document.activeElement as HTMLElement | null
          this.pos = { x: this.x, y: this.y }
          void this.$nextTick(() => {
            this.fit()
            this.focusAt(0)
          })
        } else {
          this.returnFocus?.focus?.()
          this.returnFocus = null
        }
      },
    },
  },
  methods: {
    buttons(): HTMLButtonElement[] {
      const menu = this.$refs.menu as HTMLElement | undefined
      return menu
        ? Array.from(menu.querySelectorAll<HTMLButtonElement>('button:not(:disabled)'))
        : []
    },
    fit() {
      const menu = this.$refs.menu as HTMLElement | undefined
      if (!menu) return
      const rect = menu.getBoundingClientRect()
      const margin = 6
      this.pos = {
        x: Math.max(margin, Math.min(this.x, window.innerWidth - rect.width - margin)),
        y: Math.max(margin, Math.min(this.y, window.innerHeight - rect.height - margin)),
      }
    },
    /** Focuses enabled item `index`, wrapping around (-1 = last). */
    focusAt(index: number) {
      const list = this.buttons()
      if (list.length === 0) {
        ;(this.$refs.menu as HTMLElement | undefined)?.focus()
        return
      }
      list[((index % list.length) + list.length) % list.length]?.focus()
    },
    onKeydown(event: KeyboardEvent) {
      const list = this.buttons()
      const current = list.indexOf(document.activeElement as HTMLButtonElement)
      if (event.key === 'ArrowDown') this.focusAt(current + 1)
      else if (event.key === 'ArrowUp') this.focusAt(current < 0 ? -1 : current - 1)
      else if (event.key === 'Home') this.focusAt(0)
      else if (event.key === 'End') this.focusAt(-1)
      else if (event.key === 'Escape' || event.key === 'Tab') this.close()
      else return
      event.preventDefault()
      event.stopPropagation()
    },
    choose(item: MenuItem) {
      if (item.disabled || item.separator) return
      this.$emit('select', item.id)
      this.close()
    },
    close() {
      this.$emit('close')
    },
  },
})
</script>

<style scoped>
.m-menu__catcher {
  position: fixed;
  inset: 0;
  z-index: var(--z-dropdown);
}
.m-menu {
  position: fixed;
  z-index: var(--z-dropdown);
  min-width: 190px;
  padding: var(--space-1);
  border-radius: var(--radius-md);
  border: 1px solid var(--border);
  background: var(--surface-raised);
  box-shadow: var(--shadow-lg);
  font-size: var(--text-base);
}
.m-menu:focus {
  outline: none;
}
.m-menu__item {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  width: 100%;
  height: 28px;
  padding: 0 var(--space-2) 0 var(--space-1);
  border: none;
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--text);
  font: inherit;
  text-align: left;
  cursor: default;
}
.m-menu__item:focus {
  outline: none;
  background: var(--accent);
  color: var(--accent-contrast);
}
.m-menu__item:disabled {
  color: var(--text-faint);
}
.m-menu__item--danger:not(:disabled) {
  color: var(--danger);
}
.m-menu__item--danger:focus {
  background: var(--danger);
  color: var(--danger-contrast);
}
.m-menu__check {
  width: 14px;
  text-align: center;
  font-size: var(--text-sm);
}
.m-menu__label {
  flex: 1;
}
.m-menu__shortcut {
  font-size: var(--text-sm);
  opacity: 0.6;
}
.m-menu__sep {
  height: 1px;
  margin: var(--space-1) var(--space-2);
  background: var(--border);
}
</style>
