<template>
  <MCard title="Specifications" class="specs">
    <template #actions>
      <MTooltip :text="speed.reason" placement="bottom">
        <MBadge :tone="speedTone" data-test="speed-badge" tabindex="0">
          <template #icon
            ><Zap v-if="speed.native" /><Turtle v-else-if="speed.native === false"
          /></template>
          {{ speed.label }}
        </MBadge>
      </MTooltip>
    </template>
    <dl class="specs__grid">
      <div class="specs__cell">
        <dt><Cpu /> Architecture</dt>
        <dd>
          <MBadge :tone="config.arch === 'aarch64' ? 'arm' : 'x86'">{{ archShort }}</MBadge>
          <span class="specs__sub">{{ config.system.machine }}</span>
        </dd>
      </div>
      <div class="specs__cell">
        <dt><Gauge /> CPU</dt>
        <dd data-test="spec-cpu">
          {{ config.system.cores }} {{ config.system.cores === 1 ? 'core' : 'cores' }}
          <span class="specs__sub">{{ config.system.cpu_model }}</span>
        </dd>
      </div>
      <div class="specs__cell">
        <dt><MemoryStick /> Memory</dt>
        <dd data-test="spec-memory">{{ formatMib(config.system.memory_mib) }}</dd>
      </div>
      <div class="specs__cell">
        <dt><Network /> Network</dt>
        <dd data-test="spec-network">
          {{ networkLabel }}
          <ul v-if="forwardRows.length" class="specs__forwards" data-test="spec-forwards">
            <li v-for="f in forwardRows" :key="f.key" :title="f.hint">
              <span class="specs__forward">{{ f.text }}</span>
              <span class="specs__sub">{{ f.protocol }}</span>
            </li>
          </ul>
        </dd>
      </div>
      <div class="specs__cell">
        <dt><Microchip /> Firmware</dt>
        <dd data-test="spec-firmware">
          {{ config.system.firmware === 'uefi' ? 'UEFI' : 'BIOS (SeaBIOS)' }}
        </dd>
      </div>
      <div class="specs__cell specs__cell--wide">
        <dt><HardDrive /> Drives</dt>
        <dd>
          <ul v-if="driveRows.length" class="specs__drives" data-test="spec-drives">
            <li v-for="d in driveRows" :key="d.id">
              <Disc3 v-if="d.cd" class="specs__drive-icon" />
              <HardDrive v-else class="specs__drive-icon" />
              <span class="specs__drive-name" :title="d.title">{{ d.name }}</span>
              <span class="specs__sub">{{ d.detail }}</span>
            </li>
          </ul>
          <span v-else class="specs__sub">No drives</span>
        </dd>
      </div>
    </dl>
  </MCard>
</template>

<script lang="ts">
import { defineComponent, type PropType } from 'vue'
import {
  Cpu,
  Disc3,
  Gauge,
  HardDrive,
  MemoryStick,
  Microchip,
  Network,
  Turtle,
  Zap,
} from 'lucide-vue-next'
import type { DriveStatus_Serialize, VmConfig_Serialize } from '../../bindings'
import { formatBytes, formatMib } from '../../format'
import MBadge, { type BadgeTone } from '../ui/MBadge.vue'
import MCard from '../ui/MCard.vue'
import MTooltip from '../ui/MTooltip.vue'
import type { Speed } from './speed'
import type { CdDrive } from '../../media'
import { forwardRows, type ForwardRow } from './forwards'

interface DriveRow {
  id: string
  cd: boolean
  name: string
  title: string
  detail: string
}

const IFACE: Record<string, string> = { virtio: 'VirtIO', nvme: 'NVMe', sata: 'SATA', usb: 'USB' }

function baseName(path: string): string {
  return path.split(/[\\/]/).pop() || path
}

/** The VM's hardware at a glance, with the Native/Emulated speed badge. */
export default defineComponent({
  name: 'VmSpecGrid',
  components: {
    Cpu,
    Disc3,
    Gauge,
    HardDrive,
    MBadge,
    MCard,
    MTooltip,
    MemoryStick,
    Microchip,
    Network,
    Turtle,
    Zap,
  },
  props: {
    config: { type: Object as PropType<VmConfig_Serialize>, required: true },
    /** From `vm_drives`; may be missing while loading. */
    drives: { type: Array as PropType<DriveStatus_Serialize[] | null>, default: null },
    speed: { type: Object as PropType<Speed>, required: true },
    /** The CD drives with what is in them now (live while the VM runs). */
    cds: { type: Array as PropType<CdDrive[] | null>, default: null },
  },
  computed: {
    archShort(): string {
      return this.config.arch === 'aarch64' ? 'ARM64' : 'x86_64'
    },
    speedTone(): BadgeTone {
      if (this.speed.native === true) return 'success'
      if (this.speed.native === false) return 'warning'
      return this.speed.label === 'Checking…' ? 'neutral' : 'danger'
    },
    networkLabel(): string {
      const net = this.config.network
      if (net.mode === 'vmnet_bridged') return `Bridged to ${net.bridge_interface ?? '?'} (vmnet)`
      if (net.mode === 'vmnet_shared') return 'Shared (vmnet)'
      return net.mode === 'user' ? 'Shared (NAT)' : 'None'
    },
    forwardRows(): ForwardRow[] {
      return forwardRows(this.config.network)
    },
    driveRows(): DriveRow[] {
      return this.config.drives.map((d) => {
        const status = this.drives?.find((s) => s.drive_id === d.id)
        const iface = IFACE[d.interface] ?? d.interface
        if (d.kind === 'cdrom') {
          const now = this.cds?.find((c) => c.id === d.id)
          const path = now ? now.path : d.path
          return {
            id: d.id,
            cd: true,
            name: path ? baseName(path) : now?.trayOpen ? 'Tray open' : 'Empty CD drive',
            title: path ?? '',
            detail: [`CD · ${iface}`, path && now?.trayOpen ? 'tray open' : '']
              .filter(Boolean)
              .join(' · '),
          }
        }
        const size = status?.info?.virtual_size
        const used = status?.info?.actual_size
        const parts = [size != null ? formatBytes(size) : null, iface]
        if (used != null && size != null) parts.push(`${formatBytes(used)} used`)
        if (status?.error) parts.push(status.error)
        return {
          id: d.id,
          cd: false,
          name: d.path ? baseName(d.path) : d.id,
          title: status?.path ?? d.path ?? '',
          detail: parts.filter(Boolean).join(' · '),
        }
      })
    },
  },
  methods: {
    formatMib,
  },
})
</script>

<style scoped>
.specs__grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(180px, 1fr));
  gap: var(--space-4) var(--space-5);
  margin: 0;
}
.specs__cell {
  min-width: 0;
}
.specs__cell--wide {
  grid-column: 1 / -1;
}
.specs__cell dt {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-bottom: 4px;
  font-size: var(--text-xs);
  font-weight: var(--weight-semibold);
  text-transform: uppercase;
  letter-spacing: 0.05em;
  color: var(--text-faint);
}
.specs__cell dt svg {
  width: 13px;
  height: 13px;
}
.specs__cell dd {
  display: flex;
  align-items: baseline;
  flex-wrap: wrap;
  gap: 2px var(--space-2);
  margin: 0;
  font-size: var(--text-md);
  font-weight: var(--weight-medium);
}
.specs__sub {
  font-size: var(--text-sm);
  font-weight: var(--weight-regular);
  color: var(--text-muted);
}
.specs__forwards {
  display: flex;
  flex-direction: column;
  gap: 2px;
  margin: var(--space-1) 0 0;
  padding: 0;
  list-style: none;
}
.specs__forwards li {
  display: flex;
  align-items: baseline;
  gap: var(--space-2);
}
.specs__forward {
  font-family: var(--font-mono);
  font-size: var(--text-xs);
}
.specs__drives {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
  width: 100%;
  margin: 0;
  padding: 0;
  list-style: none;
}
.specs__drives li {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  min-width: 0;
}
.specs__drive-icon {
  width: 14px;
  height: 14px;
  flex: none;
  color: var(--text-muted);
}
.specs__drive-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--text-base);
}
:deep(.m-badge[tabindex]) {
  cursor: help;
}
</style>
