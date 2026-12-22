<template>
  <section class="serial" :aria-label="`Serial console of ${title}`">
    <header class="bar">
      <span class="title">{{ title ? `Serial · ${title}` : 'Serial output' }}</span>
      <span v-if="!follow" class="paused-note">Scrolled up · auto-scroll paused</span>
      <span class="spacer" />
      <MButton size="sm" variant="ghost" data-test="serial-clear" @click="clear">Clear</MButton>
      <MButton
        v-if="closable"
        size="sm"
        variant="ghost"
        data-test="serial-close"
        @click="$emit('close')"
      >
        Close
      </MButton>
    </header>
    <p v-if="error" class="error" role="alert" data-test="serial-error">{{ error }}</p>
    <pre ref="out" class="out" :style="{ height }" data-test="serial-output" @scroll="onScroll">{{
      text
    }}</pre>
  </section>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapActions, mapState } from 'pinia'
import { call, toApiError } from '../api'
import { commands } from '../bindings'
import { useVmsStore } from '../stores/vms'
import MButton from './ui/MButton.vue'

/** Within this many pixels of the bottom counts as "at the bottom". */
const STICKY_PX = 24

/**
 * Live serial output of one VM. Starts `serial_tail` while shown; the text arrives as `vm-serial`
 * events, which the vms store collects (its `subscribe` must be active, as App makes it).
 */
export default defineComponent({
  name: 'SerialPanel',
  components: { MButton },
  props: {
    /** Show a Close button (emits `close`). */
    closable: { type: Boolean, default: true },
    /** Height of the output area (CSS length). */
    height: { type: String, default: '320px' },
    vmId: { type: String, required: true },
    /** Shown in the header, e.g. the VM name. */
    title: { type: String, default: '' },
  },
  emits: ['close'],
  data() {
    return {
      error: null as string | null,
      /** Keep scrolling to new output; false once the user scrolls up. */
      follow: true,
      /** The VM id the stream was started for. */
      tailing: null as string | null,
    }
  },
  computed: {
    ...mapState(useVmsStore, ['serial']),
    text(): string {
      return this.serial[this.vmId] ?? ''
    },
  },
  watch: {
    vmId() {
      void this.restart()
    },
    text() {
      if (this.follow) void this.$nextTick(() => this.scrollToEnd())
    },
  },
  async mounted() {
    await this.restart()
  },
  beforeUnmount() {
    this.stopTail()
  },
  methods: {
    ...mapActions(useVmsStore, ['clearSerial', 'dropSerial']),
    async restart() {
      this.stopTail()
      this.clearSerial(this.vmId)
      this.error = null
      this.follow = true
      this.tailing = this.vmId
      try {
        await call(commands.serialTail, this.vmId)
      } catch (error) {
        this.error = toApiError(error).message
      }
    },
    stopTail() {
      const id = this.tailing
      if (!id) return
      void call(commands.serialUntail, id).catch(() => {})
      this.dropSerial(id)
      this.tailing = null
    },
    scrollToEnd() {
      const el = this.$refs.out as HTMLElement | undefined
      if (el) el.scrollTop = el.scrollHeight
    },
    onScroll() {
      const el = this.$refs.out as HTMLElement | undefined
      if (el) this.follow = el.scrollHeight - el.scrollTop - el.clientHeight <= STICKY_PX
    },
    clear() {
      this.clearSerial(this.vmId)
      this.follow = true
    },
  },
})
</script>

<style scoped>
.serial {
  display: flex;
  flex-direction: column;
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  overflow: hidden;
}
.bar {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  padding: var(--space-1) var(--space-2) var(--space-1) var(--space-4);
  border-bottom: 1px solid var(--border);
  min-height: 38px;
}
.title {
  font-size: var(--text-base);
  font-weight: var(--weight-semibold);
}
.paused-note {
  font-size: var(--text-xs);
  color: var(--text-faint);
}
.spacer {
  flex: 1;
}
.error {
  margin: 0;
  padding: var(--space-2) var(--space-4);
  color: var(--danger);
  font-size: var(--text-sm);
}
.out {
  margin: 0;
  padding: var(--space-3) var(--space-4);
  overflow: auto;
  font-family: var(--font-mono);
  font-size: 12px;
  line-height: 1.45;
  white-space: pre-wrap;
  word-break: break-all;
  /* A console look in both themes. */
  background: #141417;
  color: #d9d9de;
}
</style>
