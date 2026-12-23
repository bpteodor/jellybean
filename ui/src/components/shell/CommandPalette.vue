<template>
  <Teleport to="body">
    <div v-if="open" class="palette__overlay" @mousedown.self="close">
      <div
        class="palette"
        role="dialog"
        aria-modal="true"
        aria-label="Command palette"
        data-test="palette"
        @keydown="onKeydown"
      >
        <div class="palette__search">
          <SearchIcon aria-hidden="true" />
          <input
            ref="input"
            v-model="query"
            class="palette__input"
            type="text"
            role="combobox"
            aria-expanded="true"
            :aria-controls="listId"
            :aria-activedescendant="active ? optionId(active) : undefined"
            aria-autocomplete="list"
            placeholder="Search VMs and actions…"
            spellcheck="false"
            autocomplete="off"
            data-test="palette-input"
          />
          <kbd class="palette__kbd">esc</kbd>
        </div>
        <ul :id="listId" ref="list" class="palette__list" role="listbox" aria-label="Results">
          <template v-for="(item, i) in results" :key="item.id">
            <li
              v-if="showGroups && (i === 0 || results[i - 1]?.group !== item.group)"
              class="palette__group"
              role="presentation"
            >
              {{ item.group }}
            </li>
            <li
              :id="optionId(item)"
              class="palette__item"
              :class="{ 'palette__item--active': i === index }"
              role="option"
              :aria-selected="i === index"
              :data-test="`palette-${item.id}`"
              @mousemove="index = i"
              @click="run(item)"
            >
              <span class="palette__label">{{ item.label }}</span>
              <span v-if="item.hint" class="palette__hint">{{ item.hint }}</span>
            </li>
          </template>
          <li v-if="!results.length" class="palette__empty" role="presentation">
            Nothing matches “{{ query }}”.
          </li>
        </ul>
      </div>
    </div>
  </Teleport>
</template>

<script lang="ts">
import { defineComponent, type PropType } from 'vue'
import { Search as SearchIcon } from 'lucide-vue-next'
import { searchCommands, type PaletteCommand } from '../../palette'
import { uid } from '../ui/uid'

/**
 * ⌘K: type to find a VM or an action, ↑/↓ to choose, Enter to run, Esc to close. Without a
 * query the results are grouped (VMs, Actions, App); with one they are ranked by match.
 */
export default defineComponent({
  name: 'CommandPalette',
  components: { SearchIcon },
  props: {
    open: { type: Boolean, required: true },
    commands: { type: Array as PropType<PaletteCommand[]>, required: true },
  },
  emits: {
    'update:open': (value: boolean) => typeof value === 'boolean',
  },
  data() {
    return {
      query: '',
      index: 0,
      listId: uid('palette-list'),
      returnFocus: null as HTMLElement | null,
    }
  },
  computed: {
    results(): PaletteCommand[] {
      return searchCommands(this.commands, this.query)
    },
    showGroups(): boolean {
      return !this.query.trim()
    },
    active(): PaletteCommand | undefined {
      return this.results[this.index]
    },
  },
  watch: {
    open: {
      immediate: true,
      handler(open: boolean) {
        if (!open) {
          this.returnFocus?.focus?.()
          return
        }
        this.returnFocus = document.activeElement as HTMLElement | null
        this.query = ''
        this.index = 0
        void this.$nextTick(() => (this.$refs.input as HTMLInputElement | undefined)?.focus())
      },
    },
    query() {
      this.index = 0
    },
  },
  methods: {
    optionId(item: PaletteCommand): string {
      return `${this.listId}-${item.id.replace(/[^a-zA-Z0-9_-]/g, '_')}`
    },
    close() {
      this.$emit('update:open', false)
    },
    run(item: PaletteCommand) {
      this.close()
      void item.run()
    },
    move(by: number) {
      const n = this.results.length
      if (!n) return
      this.index = (this.index + by + n) % n
      void this.$nextTick(() => {
        const el = this.active ? document.getElementById(this.optionId(this.active)) : null
        el?.scrollIntoView?.({ block: 'nearest' })
      })
    },
    onKeydown(event: KeyboardEvent) {
      switch (event.key) {
        case 'ArrowDown':
          this.move(1)
          break
        case 'ArrowUp':
          this.move(-1)
          break
        case 'Enter':
          if (this.active) this.run(this.active)
          break
        case 'Escape':
          this.close()
          break
        case 'Tab':
          // Focus stays in the search field.
          break
        default:
          return
      }
      event.preventDefault()
      event.stopPropagation()
    },
  },
})
</script>

<style scoped>
.palette__overlay {
  position: fixed;
  inset: 0;
  z-index: 60;
  display: flex;
  justify-content: center;
  align-items: flex-start;
  padding-top: 12vh;
  background: var(--scrim, rgb(0 0 0 / 30%));
}
.palette {
  display: flex;
  flex-direction: column;
  width: min(560px, calc(100vw - 32px));
  max-height: 60vh;
  border: 1px solid var(--border);
  border-radius: var(--radius-lg, 12px);
  background: var(--surface-raised);
  box-shadow: var(--shadow-lg, 0 20px 40px rgb(0 0 0 / 25%));
  overflow: hidden;
}
.palette__search {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  padding: var(--space-3) var(--space-4);
  border-bottom: 1px solid var(--border);
}
.palette__search svg {
  width: 18px;
  height: 18px;
  color: var(--text-muted);
}
.palette__input {
  flex: 1;
  min-width: 0;
  border: none;
  outline: none;
  background: transparent;
  color: var(--text);
  font: inherit;
  font-size: var(--text-lg);
}
.palette__input:focus-visible {
  box-shadow: none;
}
.palette__kbd {
  padding: 1px 6px;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  color: var(--text-muted);
  font-family: var(--font-mono);
  font-size: var(--text-xs);
}
.palette__list {
  margin: 0;
  padding: var(--space-2);
  overflow-y: auto;
  list-style: none;
}
.palette__group {
  padding: var(--space-2) var(--space-3) var(--space-1);
  color: var(--text-muted);
  font-size: var(--text-xs);
  font-weight: var(--weight-medium);
  letter-spacing: 0.04em;
  text-transform: uppercase;
}
.palette__item {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: var(--space-3);
  padding: var(--space-2) var(--space-3);
  border-radius: var(--radius-sm);
  cursor: pointer;
}
.palette__item--active {
  background: var(--primary);
  color: var(--on-primary, #fff);
}
.palette__item--active .palette__hint {
  color: inherit;
  opacity: 0.8;
}
.palette__label {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.palette__hint {
  flex-shrink: 0;
  color: var(--text-muted);
  font-size: var(--text-sm);
}
.palette__empty {
  padding: var(--space-4) var(--space-3);
  color: var(--text-muted);
}
</style>
