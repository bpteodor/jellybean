<template>
  <section class="serial" :aria-label="`Serial console of ${title}`">
    <header class="bar">
      <span class="title">Serial · {{ title }}</span>
      <span class="spacer" />
      <button class="btn small" data-test="serial-clear" @click="clear">Clear</button>
      <button class="btn small" data-test="serial-close" @click="$emit('close')">Close</button>
    </header>
    <p v-if="error" class="error" role="alert" data-test="serial-error">{{ error }}</p>
    <pre ref="out" class="out" data-test="serial-output" @scroll="onScroll">{{ text }}</pre>
  </section>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { call, toApiError } from '../api'
import { commands, events, type VmSerial } from '../bindings'
import { appendCapped, cleanSerial } from '../serial'

/** Within this many pixels of the bottom counts as "at the bottom". */
const STICKY_PX = 24

export default defineComponent({
  name: 'SerialPanel',
  props: {
    vmId: { type: String, required: true },
    /** Shown in the header, e.g. the VM name. */
    title: { type: String, default: '' },
  },
  emits: ['close'],
  data() {
    return {
      text: '',
      error: null as string | null,
      /** Keep scrolling to new output; false once the user scrolls up. */
      follow: true,
      unlisten: null as (() => void) | null,
      /** The VM id the stream was started for. */
      tailing: null as string | null,
    }
  },
  watch: {
    vmId() {
      void this.restart()
    },
  },
  async mounted() {
    this.unlisten = await events.vmSerial.listen((event) => this.receive(event.payload))
    await this.restart()
  },
  beforeUnmount() {
    this.unlisten?.()
    this.unlisten = null
    this.stopTail()
  },
  methods: {
    async restart() {
      this.stopTail()
      this.text = ''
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
      if (this.tailing) void call(commands.serialUntail, this.tailing).catch(() => {})
      this.tailing = null
    },
    receive(event: VmSerial) {
      if (event.id !== this.vmId) return
      if (event.reset) this.text = ''
      this.text = appendCapped(this.text, cleanSerial(event.chunk))
      if (this.follow) void this.$nextTick(() => this.scrollToEnd())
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
      this.text = ''
      this.follow = true
    },
  },
})
</script>

<style scoped>
.serial {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  overflow: hidden;
}
.bar {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 8px 12px;
  border-bottom: 1px solid var(--border);
}
.title {
  font-weight: 600;
}
.spacer {
  flex: 1;
}
.error {
  margin: 0;
  padding: 8px 12px;
  color: var(--danger);
}
.out {
  margin: 0;
  padding: 10px 12px;
  height: 320px;
  overflow: auto;
  font-family: ui-monospace, 'SF Mono', Menlo, Consolas, monospace;
  font-size: 12px;
  line-height: 1.45;
  white-space: pre-wrap;
  word-break: break-all;
  background: var(--bg);
}
.btn {
  font: inherit;
  padding: 3px 10px;
  font-size: 12px;
  border-radius: 8px;
  cursor: pointer;
  border: 1px solid var(--border);
  background: var(--surface);
  color: var(--text);
}
</style>
