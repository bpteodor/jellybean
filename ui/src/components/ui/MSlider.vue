<template>
  <MField :label="label" :input-id="id" :hint="hint">
    <span class="m-slider__track">
      <input
        :id="id"
        class="m-slider"
        type="range"
        :value="modelValue"
        :min="min"
        :max="max"
        :step="step"
        :disabled="disabled"
        :aria-label="label ? undefined : ariaLabel"
        :aria-valuetext="valueText"
        :style="{ '--fill': `${fillPercent}%` }"
        @input="onInput"
      />
      <span v-if="marks.length" class="m-slider__marks" aria-hidden="true">
        <span
          v-for="mark in marks"
          :key="mark.value"
          class="m-slider__mark"
          :style="{ left: `${percentOf(mark.value)}%` }"
          >{{ mark.label }}</span
        >
      </span>
    </span>
    <span v-if="showValue" class="m-slider__value">{{ valueText }}</span>
  </MField>
</template>

<script lang="ts">
import { defineComponent, type PropType } from 'vue'
import MField from './MField.vue'
import { uid } from './uid'

/** Range slider for `v-model` (a number), with an optional value label. */
export default defineComponent({
  name: 'MSlider',
  components: { MField },
  props: {
    modelValue: { type: Number, required: true },
    min: { type: Number, required: true },
    max: { type: Number, required: true },
    step: { type: Number, default: 1 },
    label: { type: String, default: '' },
    ariaLabel: { type: String, default: undefined },
    unit: { type: String, default: '' },
    hint: { type: String, default: '' },
    showValue: { type: Boolean, default: true },
    /** Labelled ticks under the track, e.g. a recommended value. */
    marks: { type: Array as PropType<{ value: number; label: string }[]>, default: () => [] },
    /** Formats the shown value (and aria-valuetext); overrides `unit`. */
    format: { type: Function as PropType<(value: number) => string>, default: null },
    disabled: { type: Boolean, default: false },
  },
  emits: {
    'update:modelValue': (value: number) => Number.isFinite(value),
  },
  data() {
    return { id: uid('slider') }
  },
  computed: {
    valueText(): string {
      if (this.format) return this.format(this.modelValue)
      return this.unit ? `${this.modelValue} ${this.unit}` : String(this.modelValue)
    },
    fillPercent(): number {
      return this.percentOf(this.modelValue)
    },
  },
  methods: {
    percentOf(value: number): number {
      const span = this.max - this.min
      if (span <= 0) return 0
      return Math.min(100, Math.max(0, ((value - this.min) / span) * 100))
    },
    onInput(event: Event) {
      const value = Number((event.target as HTMLInputElement).value)
      if (Number.isFinite(value)) this.$emit('update:modelValue', value)
    },
  },
})
</script>

<style scoped>
.m-slider__track {
  position: relative;
  display: flex;
  flex: 1;
  flex-direction: column;
  min-width: 120px;
}
.m-slider__marks {
  position: relative;
  height: 16px;
  margin: 0 8px;
}
.m-slider__mark {
  position: absolute;
  top: 0;
  transform: translateX(-50%);
  padding-top: 6px;
  color: var(--text-faint);
  font-family: var(--font-mono);
  font-size: var(--text-xs);
  white-space: nowrap;
}
.m-slider__mark::before {
  content: '';
  position: absolute;
  top: 0;
  left: 50%;
  width: 1px;
  height: 5px;
  background: var(--ink-subtle);
}
.m-slider {
  flex: 1;
  min-width: 120px;
  height: 4px;
  margin: 8px 0;
  appearance: none;
  border-radius: var(--radius-full);
  background: linear-gradient(to right, var(--accent) 0 var(--fill), var(--n-300) var(--fill) 100%);
  cursor: pointer;
}
.m-slider:disabled {
  opacity: 0.5;
  cursor: default;
}
.m-slider:focus-visible {
  outline: none;
}
.m-slider::-webkit-slider-thumb {
  appearance: none;
  width: 16px;
  height: 16px;
  border-radius: 50%;
  background: #fff;
  border: 1px solid var(--border-strong);
  box-shadow: var(--shadow-md);
}
.m-slider:focus-visible::-webkit-slider-thumb {
  box-shadow: var(--focus-ring);
}
.m-slider__value {
  min-width: 64px;
  text-align: right;
  font-size: var(--text-sm);
  font-variant-numeric: tabular-nums;
  color: var(--text-muted);
}
</style>
