<template>
  <div v-if="draft" class="step">
    <h3 class="step__title">Name and summary</h3>
    <div class="summary__name">
      <MTextInput
        :model-value="draft.name"
        label="Name"
        :error="draft.name.trim() ? '' : 'Give the VM a name.'"
        data-test="summary-name"
        data-autofocus
        @update:model-value="setName"
      />
      <fieldset class="summary__icons">
        <legend class="summary__legend">Icon</legend>
        <div role="radiogroup" aria-label="Icon" class="summary__icon-list">
          <button
            v-for="icon in icons"
            :key="icon"
            type="button"
            role="radio"
            class="summary__icon"
            :class="{ 'summary__icon--selected': currentIcon === icon }"
            :aria-checked="currentIcon === icon ? 'true' : 'false'"
            :aria-label="iconLabel(icon)"
            :title="iconLabel(icon)"
            :data-test="`summary-icon-${icon}`"
            @click="pickIcon(icon)"
          >
            <OsIcon :os="draft.os" :icon="icon" :size="32" />
          </button>
        </div>
      </fieldset>
    </div>

    <dl class="summary__list" data-test="summary-list">
      <template v-for="row in rows" :key="row.label">
        <dt>{{ row.label }}</dt>
        <dd>
          <span class="summary__value">{{ row.value }}</span>
          <button
            type="button"
            class="summary__change"
            :data-test="`summary-change-${row.step}`"
            @click="goTo(row.step)"
          >
            Change
          </button>
        </dd>
      </template>
    </dl>
  </div>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapActions, mapState } from 'pinia'
import { archLabel } from '../../../format'
import { useWizardStore, type WizardStepId } from '../../../stores/wizard'
import OsIcon from '../../art/OsIcon.vue'
import { OS_ICON_LABEL, OS_ICONS, osIconName, type OsIconName } from '../../art/osIcons'
import MTextInput from '../../ui/MTextInput.vue'
import { memoryText } from './HardwareStep.vue'

interface Row {
  label: string
  value: string
  step: WizardStepId
}

function fileName(path: string | null): string {
  return path?.split(/[\\/]/).pop() ?? ''
}

/** Step 7: name and icon, then everything chosen, each with a way back to change it. */
export default defineComponent({
  name: 'SummaryStep',
  components: { MTextInput, OsIcon },
  data() {
    return { icons: [...OS_ICONS] }
  },
  computed: {
    ...mapState(useWizardStore, [
      'draft',
      'mode',
      'bootKind',
      'isoPath',
      'importPath',
      'diskGib',
      'sharedDir',
    ]),
    currentIcon(): OsIconName {
      return osIconName(this.draft?.os, this.draft?.icon)
    },
    rows(): Row[] {
      const d = this.draft
      if (!d) return []
      const os = { linux: 'Linux', windows: 'Windows', other: 'Other' }[d.os]
      const boot =
        this.bootKind === 'iso'
          ? `ISO · ${fileName(this.isoPath)}`
          : this.bootKind === 'import'
            ? `Disk image · ${fileName(this.importPath)}`
            : 'Nothing yet'
      const rows: Row[] = [
        {
          label: 'Runs as',
          value: `${archLabel(d.arch)} · ${this.mode === 'virtualize' ? 'virtualized' : 'emulated'}`,
          step: 'mode',
        },
        { label: 'System', value: os, step: 'os' },
        { label: 'Boot', value: boot, step: 'boot' },
      ]
      if (d.arch === 'x86_64') {
        rows.push({
          label: 'Firmware',
          value: d.system.firmware === 'bios' ? 'BIOS (SeaBIOS)' : 'UEFI',
          step: 'boot',
        })
      }
      rows.push(
        {
          label: 'CPU & memory',
          value: `${d.system.cores} ${d.system.cores === 1 ? 'core' : 'cores'} · ${memoryText(d.system.memory_mib)}`,
          step: 'hardware',
        },
        {
          label: 'Disk',
          value:
            this.bootKind === 'import'
              ? `Imported · ${fileName(this.importPath)}`
              : `New · ${this.diskGib} GB`,
          step: 'storage',
        },
        {
          label: 'Shared folder',
          value: this.sharedDir
            ? `${this.sharedDir.path}${this.sharedDir.readOnly ? ' · read-only' : ''}`
            : 'None',
          step: 'sharing',
        },
      )
      return rows
    },
  },
  methods: {
    ...mapActions(useWizardStore, ['setName', 'goTo']),
    iconLabel(icon: OsIconName): string {
      return OS_ICON_LABEL[icon]
    },
    pickIcon(icon: OsIconName) {
      if (!this.draft) return
      // The OS default is stored as null so it follows the OS.
      this.draft.icon = icon === osIconName(this.draft.os, null) ? null : icon
    },
  },
})
</script>

<style src="./step.css" scoped></style>
<style scoped>
.summary__name {
  display: flex;
  align-items: flex-start;
  flex-wrap: wrap;
  gap: var(--space-5);
}
.summary__name > :first-child {
  flex: 1;
  min-width: 220px;
}
.summary__icons {
  margin: 0;
  padding: 0;
  border: none;
}
.summary__legend {
  margin-bottom: var(--space-1);
  padding: 0;
  font-size: var(--text-base);
  font-weight: var(--weight-medium);
}
.summary__icon-list {
  display: flex;
  gap: var(--space-2);
}
.summary__icon {
  display: inline-flex;
  padding: 2px;
  border: 1px solid transparent;
  border-radius: var(--radius-sm);
  background: transparent;
  cursor: pointer;
}
.summary__icon:focus-visible {
  outline: none;
  box-shadow: var(--focus-ring);
}
.summary__icon--selected {
  border-color: var(--primary);
  box-shadow: inset 0 0 0 1px var(--primary);
}
.summary__list {
  display: grid;
  grid-template-columns: max-content minmax(0, 1fr);
  margin: 0;
  border-top: 1px solid var(--divider);
}
.summary__list dt,
.summary__list dd {
  margin: 0;
  padding: var(--space-2) 0;
  border-bottom: 1px solid var(--divider);
}
.summary__list dt {
  padding-right: var(--space-6);
  color: var(--text-muted);
}
.summary__list dd {
  display: flex;
  align-items: baseline;
  gap: var(--space-3);
  min-width: 0;
}
.summary__value {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.summary__change {
  padding: 0;
  border: none;
  background: none;
  color: var(--link);
  font: inherit;
  font-size: var(--text-sm);
  cursor: pointer;
}
.summary__change:hover {
  text-decoration: underline;
}
.summary__change:focus-visible {
  outline: none;
  border-radius: 2px;
  box-shadow: var(--focus-ring);
}
</style>
