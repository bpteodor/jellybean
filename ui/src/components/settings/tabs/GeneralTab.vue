<template>
  <div v-if="draft" class="tab">
    <div class="tab__grid">
      <MTextInput
        v-model="name"
        label="Name"
        :maxlength="120"
        :disabled="locked"
        hint="Also the name of the VM's folder."
        :error="issues.name ?? ''"
        data-test="set-name"
      />
      <MSelect
        v-model="draft.os"
        label="Operating system"
        :options="osOptions"
        :disabled="locked"
        hint="Picks the default icon and a few device defaults."
        data-test="set-os"
      />
    </div>
    <div class="tab__readonly">
      <span class="tab__label">Icon</span>
      <IconPicker v-model="draft.icon" :os="draft.os" :disabled="locked" data-test="set-icon" />
    </div>
    <div class="tab__readonly">
      <span class="tab__label">Architecture</span>
      <span>{{ archText }}</span>
      <span class="tab__hint">Fixed: disks and firmware belong to it.</span>
    </div>
    <label class="tab__readonly">
      <span class="tab__label">Notes</span>
      <textarea
        v-model="draft.notes"
        class="general__notes"
        rows="5"
        placeholder="Password hints, what this VM is for, how to log in…"
        spellcheck="true"
        data-test="set-notes"
      />
      <span class="tab__hint">Notes can be changed any time, even while the VM runs.</span>
    </label>
  </div>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapState, mapWritableState } from 'pinia'
import { archLabel } from '../../../format'
import { useSettingsStore } from '../../../stores/settings'
import IconPicker from '../../art/IconPicker.vue'
import MSelect from '../../ui/MSelect.vue'
import MTextInput from '../../ui/MTextInput.vue'
import { OS_OPTIONS } from '../options'

/** Name, OS, icon, architecture and notes. */
export default defineComponent({
  name: 'GeneralTab',
  components: { IconPicker, MSelect, MTextInput },
  data() {
    return { osOptions: OS_OPTIONS }
  },
  computed: {
    ...mapState(useSettingsStore, ['draft', 'locked', 'issues']),
    ...mapWritableState(useSettingsStore, ['name']),
    archText(): string {
      return this.draft ? archLabel(this.draft.arch) : ''
    },
  },
})
</script>

<style src="./tab.css" scoped></style>
<style scoped>
.general__notes {
  display: block;
  width: 100%;
  min-height: 96px;
  padding: var(--space-2) var(--space-3);
  border: 1px solid var(--border-strong);
  border-radius: var(--radius-sm);
  background: var(--surface-raised);
  color: var(--text);
  font: inherit;
  font-size: var(--text-base);
  line-height: var(--leading-normal);
  resize: vertical;
}
.general__notes::placeholder {
  color: var(--placeholder);
}
.general__notes:focus-visible {
  outline: none;
  border-color: var(--accent);
  box-shadow: var(--focus-ring);
}
</style>
