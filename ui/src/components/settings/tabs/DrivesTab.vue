<template>
  <div v-if="draft" class="tab">
    <p v-if="!draft.drives.length" class="tab__empty">This VM has no drives.</p>
    <ul v-else class="drives">
      <li
        v-for="drive in draft.drives"
        :key="drive.id"
        class="drives__item"
        :data-test="`set-drive-${drive.id}`"
      >
        <component :is="drive.kind === 'cdrom' ? 'Disc' : 'HardDrive'" aria-hidden="true" />
        <div class="drives__text">
          <span class="drives__name">{{ fileName(drive.path) }}</span>
          <span class="tab__hint">
            {{ drive.kind === 'cdrom' ? 'CD/DVD' : 'Disk' }} · {{ drive.id }}
          </span>
        </div>
        <MSelect
          v-model="drive.interface"
          :aria-label="`Interface of ${drive.id}`"
          :options="interfaceOptions"
          :disabled="locked"
        />
        <MButton
          v-if="drive.kind === 'cdrom' && drive.path"
          size="sm"
          variant="ghost"
          :disabled="locked"
          :data-test="`eject-${drive.id}`"
          @click="drive.path = null"
        >
          Eject
        </MButton>
        <span v-else aria-hidden="true" />
      </li>
    </ul>
    <p class="tab__hint">
      Add disks with <strong>Import Disk…</strong> and ISOs with <strong>Attach ISO…</strong> in the
      VM's context menu.
    </p>
  </div>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapState } from 'pinia'
import { Disc, HardDrive } from 'lucide-vue-next'
import { useSettingsStore } from '../../../stores/settings'
import MButton from '../../ui/MButton.vue'
import MSelect from '../../ui/MSelect.vue'
import { fileName, INTERFACE_OPTIONS } from '../options'

/** The VM's disks and CD drives. */
export default defineComponent({
  name: 'DrivesTab',
  components: { Disc, HardDrive, MButton, MSelect },
  data() {
    return { interfaceOptions: INTERFACE_OPTIONS }
  },
  computed: {
    ...mapState(useSettingsStore, ['draft', 'locked']),
  },
  methods: { fileName },
})
</script>

<style src="./tab.css" scoped></style>
<style scoped>
.drives {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}
.drives__item {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr) 150px 72px;
  align-items: center;
  gap: var(--space-3);
  padding: var(--space-2) var(--space-3);
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
}
.drives__item :deep(select) {
  width: 100%;
}
.drives__item > svg {
  width: 18px;
  height: 18px;
  color: var(--text-muted);
}
.drives__text {
  display: flex;
  flex-direction: column;
  min-width: 0;
}
.drives__name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-weight: var(--weight-medium);
}
</style>
