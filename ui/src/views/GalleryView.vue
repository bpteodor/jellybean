<template>
  <div class="gallery">
    <header class="gallery__intro">
      <h1>Component gallery</h1>
      <p>Every base component, in the light and the dark theme. Development builds only.</p>
    </header>
    <div class="gallery__themes">
      <section
        v-for="theme in themes"
        :key="theme"
        class="gallery__theme"
        :data-theme="theme"
        :data-test="`theme-${theme}`"
      >
        <h2 class="gallery__theme-title">{{ theme === 'light' ? 'Light' : 'Dark' }}</h2>

        <div class="gallery__group">
          <h3>Buttons</h3>
          <div class="gallery__row">
            <MButton variant="primary">Primary</MButton>
            <MButton>Secondary</MButton>
            <MButton variant="ghost">Ghost</MButton>
            <MButton variant="danger">Danger</MButton>
          </div>
          <div class="gallery__row">
            <MButton variant="primary" size="sm">Small</MButton>
            <MButton variant="primary" size="lg">Large</MButton>
            <MButton loading>Loading</MButton>
            <MButton disabled>Disabled</MButton>
          </div>
          <div class="gallery__row">
            <MIconButton label="New VM"><Plus /></MIconButton>
            <MIconButton label="Sidebar" toggle active><PanelLeft /></MIconButton>
            <MIconButton label="Settings" disabled><Settings /></MIconButton>
            <MButton variant="primary"
              ><template #icon><Play /></template>Start</MButton
            >
            <MButton
              ><template #icon><Pause /></template>Pause</MButton
            >
            <MButton variant="ghost"
              ><template #icon><Square /></template>Stop</MButton
            >
          </div>
        </div>

        <div class="gallery__group">
          <h3>Inputs</h3>
          <div class="gallery__grid">
            <MTextInput
              v-model="text"
              label="Name"
              placeholder="My VM"
              hint="Shown in the sidebar"
            />
            <MTextInput v-model="empty" label="With error" error="A name is required" />
            <MNumberInput v-model="cores" label="CPU cores" :min="1" :max="16" unit="cores" />
            <MSelect v-model="network" label="Network" :options="networkOptions" />
          </div>
          <MSlider v-model="memory" label="Memory" :min="512" :max="16384" :step="512" unit="MB" />
          <div class="gallery__row">
            <MToggle v-model="uefi" label="UEFI firmware" />
            <MToggle :model-value="false" label="Disabled" disabled />
          </div>
        </div>

        <div class="gallery__group">
          <h3>Badges &amp; status</h3>
          <div class="gallery__row">
            <MBadge tone="arm">ARM64</MBadge>
            <MBadge tone="x86">x86_64</MBadge>
            <MBadge tone="success">Native</MBadge>
            <MBadge tone="warning">Emulated</MBadge>
            <MBadge tone="danger">Crashed</MBadge>
            <MBadge>Neutral</MBadge>
            <MBadge tone="accent" solid>Solid</MBadge>
          </div>
          <div class="gallery__row">
            <span v-for="s in states" :key="s" class="gallery__dot">
              <MStatusDot :state="s" />
              {{ s }}
            </span>
          </div>
          <div class="gallery__row">
            <MTooltip text="Runs on the hypervisor at near-native speed.">
              <MBadge tone="success">Hover me</MBadge>
            </MTooltip>
            <MTooltip text="Shown below." placement="bottom">
              <MButton size="sm">Tooltip below</MButton>
            </MTooltip>
          </div>
        </div>

        <div class="gallery__group">
          <h3>Surfaces</h3>
          <MCard title="Card title">
            <template #actions><MButton size="sm" variant="ghost">Action</MButton></template>
            Cards are 12 px rounded surfaces with a 1 px border — no shadows.
          </MCard>
          <MTabs v-model="tab" :tabs="tabs">
            <template #overview><p class="gallery__muted">Overview content</p></template>
            <template #serial><p class="gallery__muted">Serial content</p></template>
          </MTabs>
          <MCard padding="none">
            <MEmptyState
              title="Nothing here yet"
              description="Empty states fill blank areas."
              compact
            >
              <template #actions><MButton variant="primary" size="sm">Create</MButton></template>
            </MEmptyState>
          </MCard>
        </div>

        <div class="gallery__group">
          <h3>Icons &amp; art</h3>
          <div class="gallery__row">
            <OsIcon v-for="os in osIcons" :key="os" :icon="os" :size="40" />
            <AppMark :size="40" />
            <AppMark :size="40" tile />
          </div>
          <div class="gallery__row">
            <CandyJar :width="200" />
            <CandyJar :width="160" :open="false" />
            <svg viewBox="0 0 640 200" width="320" height="100" class="gallery__scatter">
              <JellyBean
                v-for="(color, i) in candy"
                :key="color"
                :x="60 + i * 86"
                :y="100"
                :rotate="i * 25 - 60"
                :scale="1.6"
                :color="color"
              />
            </svg>
          </div>
        </div>

        <div class="gallery__group">
          <h3>Feedback</h3>
          <div class="gallery__row">
            <MButton @click="dialogOpen = true">Open dialog</MButton>
            <MButton variant="danger" @click="confirmOpen = true">Confirm dialog</MButton>
            <MButton @click="toast('info')">Info toast</MButton>
            <MButton @click="toast('success')">Success toast</MButton>
            <MButton @click="toast('error')">Error toast</MButton>
          </div>
          <div class="gallery__toasts">
            <MToast kind="info" title="Info" message="A neutral message." />
            <MToast kind="success" title="VM started" />
            <MToast kind="warning" title="Shutdown timed out" message="Force stop instead?" />
            <MToast kind="error" title="Could not start" message="QEMU exited with code 1." />
          </div>
        </div>
      </section>
    </div>

    <MDialog v-model:open="dialogOpen" title="A dialog">
      Dialogs trap focus and close on Esc or a click outside.
      <template #footer>
        <MButton variant="primary" @click="dialogOpen = false">Done</MButton>
      </template>
    </MDialog>
    <MConfirmDialog
      v-model:open="confirmOpen"
      title="Move “Alpine” to the Trash?"
      message="Its disks go with it."
      confirm-label="Move to Trash"
      danger
      @confirm="confirmOpen = false"
    />
  </div>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapActions } from 'pinia'
import { Pause, PanelLeft, Play, Plus, Settings, Square } from 'lucide-vue-next'
import { useToastsStore, type ToastKind } from '../stores/toasts'
import AppMark from '../components/art/AppMark.vue'
import CandyJar from '../components/art/CandyJar.vue'
import JellyBean from '../components/art/JellyBean.vue'
import { CANDY } from '../components/art/bean'
import OsIcon from '../components/art/OsIcon.vue'
import { OS_ICONS } from '../components/art/osIcons'
import MBadge from '../components/ui/MBadge.vue'
import MButton from '../components/ui/MButton.vue'
import MCard from '../components/ui/MCard.vue'
import MConfirmDialog from '../components/ui/MConfirmDialog.vue'
import MDialog from '../components/ui/MDialog.vue'
import MEmptyState from '../components/ui/MEmptyState.vue'
import MIconButton from '../components/ui/MIconButton.vue'
import MNumberInput from '../components/ui/MNumberInput.vue'
import MSelect from '../components/ui/MSelect.vue'
import MSlider from '../components/ui/MSlider.vue'
import MStatusDot, { type DotState } from '../components/ui/MStatusDot.vue'
import MTabs from '../components/ui/MTabs.vue'
import MTextInput from '../components/ui/MTextInput.vue'
import MToast from '../components/ui/MToast.vue'
import MToggle from '../components/ui/MToggle.vue'
import MTooltip from '../components/ui/MTooltip.vue'

/** Dev-only page (route `/gallery`) showing every base component in both themes. */
export default defineComponent({
  name: 'GalleryView',
  components: {
    AppMark,
    CandyJar,
    JellyBean,
    OsIcon,
    PanelLeft,
    Pause,
    Play,
    Plus,
    Settings,
    Square,
    MBadge,
    MButton,
    MCard,
    MConfirmDialog,
    MDialog,
    MEmptyState,
    MIconButton,
    MNumberInput,
    MSelect,
    MSlider,
    MStatusDot,
    MTabs,
    MTextInput,
    MToast,
    MToggle,
    MTooltip,
  },
  data() {
    return {
      themes: ['light', 'dark'] as const,
      osIcons: OS_ICONS,
      candy: CANDY,
      states: ['stopped', 'starting', 'running', 'paused', 'stopping', 'crashed'] as DotState[],
      text: 'Alpine',
      empty: '',
      cores: 4,
      memory: 2048,
      uefi: true,
      network: 'shared',
      networkOptions: [
        { value: 'shared', label: 'Shared (NAT)' },
        { value: 'none', label: 'None' },
      ],
      tab: 'overview',
      tabs: [
        { id: 'overview', label: 'Overview' },
        { id: 'serial', label: 'Serial' },
        { id: 'logs', label: 'Logs', disabled: true },
      ],
      dialogOpen: false,
      confirmOpen: false,
    }
  },
  methods: {
    ...mapActions(useToastsStore, ['push']),
    toast(kind: ToastKind) {
      this.push({ kind, title: `A ${kind} toast`, message: 'Sent from the gallery.' })
    },
  },
})
</script>

<style scoped>
.gallery__intro h1 {
  margin: 0 0 var(--space-1);
  font-size: var(--text-2xl);
}
.gallery__intro p {
  margin: 0 0 var(--space-6);
  color: var(--text-muted);
}
.gallery__themes {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(440px, 1fr));
  gap: var(--space-6);
}
.gallery__theme {
  display: flex;
  flex-direction: column;
  gap: var(--space-6);
  padding: var(--space-6);
  border-radius: var(--radius-lg);
  border: 1px solid var(--border);
  background: var(--bg);
  color: var(--text);
}
.gallery__theme-title {
  margin: 0;
  font-size: var(--text-lg);
}
.gallery__group {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}
.gallery__group h3 {
  margin: 0;
  font-size: var(--text-xs);
  font-weight: var(--weight-semibold);
  text-transform: uppercase;
  letter-spacing: 0.06em;
  color: var(--text-faint);
}
.gallery__row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-2);
}
.gallery__grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: var(--space-3);
}
.gallery__dot {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  margin-right: var(--space-3);
  font-size: var(--text-sm);
  color: var(--text-muted);
}
.gallery__muted {
  margin: 0;
  color: var(--text-muted);
}
.gallery__toasts {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}
</style>
