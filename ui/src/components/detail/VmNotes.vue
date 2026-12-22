<template>
  <MCard title="Notes" class="notes">
    <template #actions>
      <span class="notes__status" :class="`notes__status--${status}`" data-test="notes-status">
        {{ statusText }}
      </span>
    </template>
    <textarea
      v-model="text"
      class="notes__field"
      rows="4"
      placeholder="Password hints, what this VM is for, how to log in…"
      aria-label="Notes"
      spellcheck="true"
      data-test="notes"
      @input="schedule"
      @blur="flush()"
    />
  </MCard>
</template>

<script lang="ts">
import { defineComponent, type PropType } from 'vue'
import { toApiError } from '../../api'
import { useToastsStore } from '../../stores/toasts'
import MCard from '../ui/MCard.vue'

type Status = 'idle' | 'pending' | 'saving' | 'saved' | 'error'

/**
 * Free-text notes for a VM, saved to `vm.toml` after typing pauses (`delay` ms), on blur, and when
 * the VM or page changes. The parent provides `save`, which returns the saved notes.
 */
export default defineComponent({
  name: 'VmNotes',
  components: { MCard },
  props: {
    vmId: { type: String, required: true },
    /** The notes as stored. */
    notes: { type: String, required: true },
    save: {
      type: Function as PropType<(id: string, notes: string) => Promise<unknown>>,
      required: true,
    },
    delay: { type: Number, default: 800 },
  },
  data() {
    return {
      text: this.notes,
      status: 'idle' as Status,
      error: '',
      timer: undefined as ReturnType<typeof setTimeout> | undefined,
    }
  },
  computed: {
    statusText(): string {
      switch (this.status) {
        case 'pending':
          return 'Edited'
        case 'saving':
          return 'Saving…'
        case 'saved':
          return 'Saved'
        case 'error':
          return `Not saved: ${this.error}`
        default:
          return ''
      }
    },
  },
  watch: {
    vmId(_: string, oldId: string) {
      void this.flush(oldId)
      this.text = this.notes
      this.status = 'idle'
    },
    notes(stored: string) {
      // Take outside changes unless the user has unsaved edits.
      if (this.status !== 'pending' && this.status !== 'saving') this.text = stored
    },
  },
  beforeUnmount() {
    void this.flush()
  },
  methods: {
    schedule() {
      this.status = 'pending'
      clearTimeout(this.timer)
      this.timer = setTimeout(() => void this.flush(), this.delay)
    },
    /** Saves pending edits now (for `id`, default the current VM). */
    async flush(vmId?: string) {
      const id = vmId ?? this.vmId
      clearTimeout(this.timer)
      this.timer = undefined
      if (this.status !== 'pending') return
      const text = this.text
      this.status = 'saving'
      try {
        await this.save(id, text)
        if (id !== this.vmId) return // switched VMs meanwhile; that page has its own state
        if (this.text === text) this.status = 'saved'
        else this.schedule()
      } catch (error) {
        if (id !== this.vmId) {
          useToastsStore().push({
            kind: 'error',
            title: 'Notes were not saved',
            message: toApiError(error).message,
          })
          return
        }
        this.status = 'error'
        this.error = toApiError(error).message
      }
    },
  },
})
</script>

<style scoped>
.notes__field {
  display: block;
  width: 100%;
  min-height: 80px;
  padding: var(--space-2) var(--space-3);
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  background: var(--surface-sunken);
  color: var(--text);
  font: inherit;
  font-size: var(--text-base);
  line-height: var(--leading-normal);
  resize: vertical;
}
.notes__field::placeholder {
  color: var(--text-faint);
}
.notes__field:focus-visible {
  outline: none;
  border-color: var(--accent);
  box-shadow: var(--focus-ring);
}
.notes__status {
  font-size: var(--text-sm);
  color: var(--text-faint);
}
.notes__status--error {
  color: var(--danger);
}
</style>
