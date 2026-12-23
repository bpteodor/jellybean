<template>
  <MDialog
    :open="open"
    :title="title"
    size="lg"
    persistent
    @dismiss="cancel"
    @update:open="(value: boolean) => (value ? null : cancel())"
  >
    <div class="wizard" data-test="wizard">
      <ol class="wizard__steps" aria-label="Steps">
        <li v-for="(step, index) in steps" :key="step.id">
          <button
            type="button"
            class="wizard__step"
            :class="{
              'wizard__step--current': index === currentIndex,
              'wizard__step--done': index < currentIndex,
            }"
            :aria-current="index === currentIndex ? 'step' : undefined"
            :disabled="busy || !reachable(index)"
            :data-test="`wizard-step-${step.id}`"
            @click="go(index)"
          >
            <span class="wizard__step-num" aria-hidden="true">
              <Check v-if="index < currentIndex" />
              <template v-else>{{ index + 1 }}</template>
            </span>
            <span class="wizard__step-label">
              {{ step.label }}
              <span v-if="step.optional" class="wizard__optional">optional</span>
            </span>
          </button>
        </li>
      </ol>
      <section
        ref="pane"
        class="wizard__pane"
        :aria-label="current?.label"
        tabindex="-1"
        data-autofocus
        data-test="wizard-pane"
      >
        <slot :name="modelValue" />
      </section>
    </div>

    <template #footer>
      <MButton variant="ghost" :disabled="busy" data-test="wizard-cancel" @click="cancel">
        Cancel
      </MButton>
      <div class="wizard__status" aria-live="polite">
        <template v-if="progress !== null">
          <ProgressBar :percent="progress" :label="progressLabel" data-test="wizard-progress" />
          <span class="wizard__status-text">{{ progressLabel }} {{ Math.round(progress) }} %</span>
        </template>
        <span v-else-if="error" class="wizard__error" role="alert" data-test="wizard-error">{{
          error
        }}</span>
      </div>
      <MButton v-if="currentIndex > 0" :disabled="busy" data-test="wizard-back" @click="back">
        Back
      </MButton>
      <MButton
        v-if="!isLast"
        variant="primary"
        :disabled="!currentValid"
        data-test="wizard-next"
        @click="next"
      >
        Next
      </MButton>
      <MButton
        v-else
        variant="primary"
        :disabled="!allValid"
        :loading="busy"
        data-test="wizard-create"
        @click="$emit('create')"
      >
        {{ createLabel }}
      </MButton>
    </template>
  </MDialog>

  <MConfirmDialog
    :open="confirmingDiscard"
    title="Discard this VM?"
    message="The settings you chose so far are not saved."
    confirm-label="Discard"
    cancel-label="Keep editing"
    danger
    @confirm="discard"
    @update:open="confirmingDiscard = $event"
  />
</template>

<script lang="ts">
import { defineComponent, type PropType } from 'vue'
import { Check } from 'lucide-vue-next'
import MButton from '../ui/MButton.vue'
import MConfirmDialog from '../ui/MConfirmDialog.vue'
import MDialog from '../ui/MDialog.vue'
import ProgressBar from '../ProgressBar.vue'

export interface WizardStep {
  id: string
  label: string
  /** Whether the step's answers are complete (Next is blocked otherwise). */
  valid: boolean
  optional?: boolean
}

/**
 * The New VM stepper: a step list, one pane per step (slot named after the step id) and
 * Back / Next / Create. Next is blocked until the step is valid; Esc, a backdrop click or
 * Cancel ask before discarding a started draft.
 */
export default defineComponent({
  name: 'NewVmWizard',
  components: { Check, MButton, MConfirmDialog, MDialog, ProgressBar },
  props: {
    open: { type: Boolean, required: true },
    steps: { type: Array as PropType<WizardStep[]>, required: true },
    /** The current step's id. */
    modelValue: { type: String, required: true },
    title: { type: String, default: 'New VM' },
    createLabel: { type: String, default: 'Create' },
    /** Something was chosen: closing asks first. */
    dirty: { type: Boolean, default: false },
    /** Creating: navigation is locked. */
    busy: { type: Boolean, default: false },
    /** Progress while creating, 0–100 (null hides the bar). */
    progress: { type: Number as PropType<number | null>, default: null },
    progressLabel: { type: String, default: 'Creating…' },
    /** Why creating failed. */
    error: { type: String, default: '' },
  },
  emits: {
    'update:modelValue': (id: string) => typeof id === 'string',
    'update:open': (value: boolean) => typeof value === 'boolean',
    create: () => true,
  },
  data() {
    return { confirmingDiscard: false }
  },
  computed: {
    currentIndex(): number {
      return Math.max(
        0,
        this.steps.findIndex((s) => s.id === this.modelValue),
      )
    },
    current(): WizardStep | undefined {
      return this.steps[this.currentIndex]
    },
    currentValid(): boolean {
      return this.current?.valid ?? false
    },
    isLast(): boolean {
      return this.currentIndex === this.steps.length - 1
    },
    allValid(): boolean {
      return this.steps.every((s) => s.valid)
    },
  },
  watch: {
    /** Keyboard focus follows the step: it lands on the new pane, not the old button. */
    modelValue() {
      void this.$nextTick(() => (this.$refs.pane as HTMLElement | undefined)?.focus())
    },
  },
  methods: {
    /** A step can be opened when every step before it is valid. */
    reachable(index: number): boolean {
      return this.steps.slice(0, index).every((s) => s.valid)
    },
    go(index: number) {
      const step = this.steps[index]
      if (step && this.reachable(index)) this.$emit('update:modelValue', step.id)
    },
    next() {
      if (this.currentValid) this.go(this.currentIndex + 1)
    },
    back() {
      this.go(this.currentIndex - 1)
    },
    cancel() {
      if (this.busy) return
      if (this.dirty) this.confirmingDiscard = true
      else this.$emit('update:open', false)
    },
    discard() {
      this.confirmingDiscard = false
      this.$emit('update:open', false)
    },
  },
})
</script>

<style scoped>
.wizard {
  display: grid;
  grid-template-columns: 210px 1fr;
  gap: var(--space-6);
  min-height: 420px;
}
.wizard__steps {
  list-style: none;
  margin: 0;
  padding: 0 var(--space-4) 0 0;
  border-right: 1px solid var(--border);
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.wizard__step {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  width: 100%;
  padding: 6px var(--space-2);
  border: none;
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--text-muted);
  font: inherit;
  font-size: var(--text-base);
  text-align: left;
  cursor: pointer;
}
.wizard__step:not(:disabled):hover {
  background: var(--surface-hover);
}
.wizard__step:disabled {
  cursor: default;
  color: var(--text-faint);
}
.wizard__step:focus-visible {
  outline: none;
  box-shadow: var(--focus-ring);
}
.wizard__step--current {
  color: var(--text);
  font-weight: var(--weight-semibold);
}
.wizard__step-num {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex: none;
  width: 22px;
  height: 22px;
  border-radius: 50%;
  border: 1px solid var(--border-strong);
  font-family: var(--font-mono);
  font-size: var(--text-xs);
  font-weight: var(--weight-medium);
}
.wizard__step--current .wizard__step-num {
  border-color: var(--primary);
  background: var(--primary);
  color: var(--on-primary);
}
.wizard__step--done .wizard__step-num {
  border-color: var(--moss);
  background: var(--moss);
  color: var(--on-earth);
}
.wizard__step-num svg {
  width: 13px;
  height: 13px;
}
.wizard__step-label {
  display: flex;
  flex-direction: column;
}
.wizard__optional {
  color: var(--text-faint);
  font-family: var(--font-mono);
  font-size: var(--text-xs);
  font-weight: var(--weight-regular);
}
.wizard__pane {
  min-width: 0;
}
.wizard__pane:focus {
  outline: none;
}
.wizard__status {
  display: flex;
  flex: 1;
  align-items: center;
  gap: var(--space-3);
  min-width: 0;
  padding: 0 var(--space-4);
}
.wizard__status .progress {
  flex: 1;
  max-width: 240px;
}
.wizard__status-text {
  color: var(--text-muted);
  font-family: var(--font-mono);
  font-size: var(--text-sm);
  white-space: nowrap;
}
.wizard__error {
  color: var(--danger);
  font-size: var(--text-sm);
}
</style>
