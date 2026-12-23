<template>
  <div v-if="draft" class="tab">
    <div class="tab__grid">
      <MTextInput
        v-model="name"
        label="Name"
        :maxlength="120"
        :disabled="locked"
        hint="Also the name of the VM's folder."
        data-test="set-name"
      />
      <MSelect
        v-model="draft.os"
        label="Operating system"
        :options="osOptions"
        :disabled="locked"
        hint="Picks the icon and a few device defaults."
        data-test="set-os"
      />
      <div class="tab__readonly">
        <span class="tab__label">Architecture</span>
        <span>{{ archText }}</span>
        <span class="tab__hint">Fixed: disks and firmware belong to it.</span>
      </div>
    </div>
  </div>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapState, mapWritableState } from 'pinia'
import { archLabel } from '../../../format'
import { useSettingsStore } from '../../../stores/settings'
import MSelect from '../../ui/MSelect.vue'
import MTextInput from '../../ui/MTextInput.vue'
import { OS_OPTIONS } from '../options'

/** Name, OS and architecture. */
export default defineComponent({
  name: 'GeneralTab',
  components: { MSelect, MTextInput },
  data() {
    return { osOptions: OS_OPTIONS }
  },
  computed: {
    ...mapState(useSettingsStore, ['draft', 'locked']),
    ...mapWritableState(useSettingsStore, ['name']),
    archText(): string {
      return this.draft ? archLabel(this.draft.arch) : ''
    },
  },
})
</script>

<style src="./tab.css" scoped></style>
