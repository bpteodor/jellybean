<template>
  <div class="m-terminal" :class="[`m-terminal--${size}`, { 'm-terminal--panel': panel }]">
    <p v-if="comment" class="m-terminal__comment">// {{ comment }}</p>
    <p class="m-terminal__line" :aria-live="live ? 'polite' : undefined">
      <span class="m-terminal__prompt" aria-hidden="true">&gt;</span>
      {{ text }}<span class="m-terminal__cursor" aria-hidden="true" />
    </p>
  </div>
</template>

<script lang="ts">
import { defineComponent, type PropType } from 'vue'

/**
 * The design system's TerminalLine: lowercase, present tense, under ~40 characters, at most one
 * per view. On the panel the prompt and cursor are coral; on surfaces the cursor is signal red.
 */
export default defineComponent({
  name: 'MTerminalLine',
  props: {
    text: { type: String, required: true },
    /** Optional `// comment` line above. */
    comment: { type: String, default: '' },
    size: { type: String as PropType<'md' | 'xl'>, default: 'md' },
    /** Drawn on the near-black panel. */
    panel: { type: Boolean, default: false },
    /** Announce changes (status lines). */
    live: { type: Boolean, default: false },
  },
})
</script>

<style scoped>
.m-terminal {
  --term-text: var(--ink);
  --term-accent: var(--primary);
  --term-comment: var(--ink-subtle);
  font-family: var(--font-mono);
  font-weight: var(--weight-medium);
}
.m-terminal--panel {
  --term-text: var(--panel-heading);
  --term-accent: var(--highlight);
  --term-comment: var(--highlight);
}
.m-terminal p {
  margin: 0;
}
.m-terminal__comment {
  margin-bottom: var(--space-1) !important;
  color: var(--term-comment);
  font-size: var(--text-sm);
  font-weight: var(--weight-regular);
}
.m-terminal__line {
  color: var(--term-text);
  font-size: var(--text-terminal);
  line-height: 24px;
  white-space: nowrap;
}
.m-terminal--xl .m-terminal__line {
  font-size: 32px;
  line-height: 40px;
}
.m-terminal__prompt {
  color: var(--term-accent);
}
.m-terminal__cursor {
  display: inline-block;
  width: 0.55em;
  height: 1em;
  margin-left: 2px;
  vertical-align: -0.12em;
  background: var(--term-accent);
  animation: m-terminal-blink 1s steps(1) infinite;
}
@keyframes m-terminal-blink {
  50% {
    opacity: 0;
  }
}
@media (prefers-reduced-motion: reduce) {
  .m-terminal__cursor {
    animation: none;
  }
}
</style>
