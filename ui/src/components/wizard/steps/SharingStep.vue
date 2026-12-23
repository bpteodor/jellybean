<template>
  <div class="step">
    <h3 class="step__title">Share a folder</h3>
    <p class="step__lead">
      Optional. A folder on your Mac the guest can mount (as <code>{{ tag }}</code>, via 9p). Skip
      it with Next — you can add one later.
    </p>
    <div class="sharing__row">
      <code v-if="sharedDir" class="sharing__path" data-test="share-path">{{
        sharedDir.path
      }}</code>
      <span v-else class="sharing__none">No folder shared</span>
      <MButton size="sm" data-test="share-choose" @click="choose">
        {{ sharedDir ? 'Change…' : 'Choose folder…' }}
      </MButton>
      <MButton
        v-if="sharedDir"
        size="sm"
        variant="ghost"
        data-test="share-remove"
        @click="sharedDir = null"
      >
        Don't share
      </MButton>
    </div>
    <div v-if="sharedDir" class="sharing__ro">
      <MToggle
        :model-value="sharedDir.readOnly"
        label="Read-only"
        data-test="share-read-only"
        @update:model-value="sharedDir.readOnly = $event"
      />
      <span class="sharing__hint">The guest can read the files but not change them.</span>
    </div>
  </div>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapWritableState } from 'pinia'
import { open } from '@tauri-apps/plugin-dialog'
import { useWizardStore } from '../../../stores/wizard'
import MButton from '../../ui/MButton.vue'
import MToggle from '../../ui/MToggle.vue'

/** Step 6 (optional): a host folder to share, read-only or not. */
export default defineComponent({
  name: 'SharingStep',
  components: { MButton, MToggle },
  data() {
    return { tag: 'share' }
  },
  computed: {
    ...mapWritableState(useWizardStore, ['sharedDir']),
  },
  methods: {
    async choose() {
      const path = await open({ multiple: false, directory: true })
      if (typeof path === 'string') {
        this.sharedDir = { path, readOnly: this.sharedDir?.readOnly ?? false }
      }
    },
  },
})
</script>

<style src="./step.css" scoped></style>
<style scoped>
.sharing__row {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  min-width: 0;
}
.sharing__path {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.sharing__ro {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}
.sharing__hint {
  color: var(--text-muted);
  font-size: var(--text-sm);
}
.sharing__none {
  color: var(--text-faint);
}
</style>
