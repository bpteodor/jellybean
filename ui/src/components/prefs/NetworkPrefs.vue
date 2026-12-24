<template>
  <div class="tab">
    <section class="prefs__section">
      <h3 class="tab__label net-help">
        Virtual networks
        <MTooltip wide align="start" placement="bottom" :delay="150">
          <button
            type="button"
            class="net-help__icon"
            aria-label="NAT, Shared and Bridged networks explained"
            data-test="vmnet-help"
          >
            <CircleHelp />
          </button>
          <template #content>
            <div class="net-help__text" data-test="vmnet-help-text">
              <p>
                <strong>NAT</strong> — the guest reaches the internet through your Mac, but has no
                address anything can connect to (only port forwards). No setup.
              </p>
              <p>
                <strong>Shared</strong> — the guest gets its own address on a private network inside
                your Mac (e.g. 192.168.107.x). Your Mac is the gateway and hands out the addresses.
                Your Mac and other guests on it reach the guest by IP; other devices on your LAN
                don't see it. It doesn't change when your Mac changes Wi-Fi or goes offline.
              </p>
              <p>
                <strong>Bridged</strong> — the guest joins your real network like another computer:
                it gets an address from your router and every device on the LAN can reach it. It is
                tied to one Mac interface (Wi-Fi, Ethernet); some company or guest networks don't
                allow the extra device.
              </p>
              <p>
                <strong>Which one?</strong> NAT for internet only; Shared to SSH or browse to the
                guest from your Mac without exposing it; Bridged when other devices must reach it. A
                VM can combine them with several network cards.
              </p>
            </div>
          </template>
        </MTooltip>
      </h3>
      <span class="tab__hint">
        NAT works without setup. The Shared network and Bridged networks need socket_vmnet, a small
        helper that runs with administrator rights. Jellybean installs it for you; macOS asks for
        your password once per change.
      </span>
    </section>

    <p v-if="loading && !status" class="tab__hint">Checking…</p>
    <p v-else-if="status && !status.supported" class="tab__hint" data-test="vmnet-unsupported">
      Shared and Bridged networks need macOS (vmnet).
    </p>

    <template v-else-if="status">
      <section class="prefs__section" data-test="vmnet-binary">
        <h3 class="tab__label">socket_vmnet</h3>
        <p class="tab__hint">{{ binaryText }}</p>
        <div v-if="!binaryReady" class="prefs__actions">
          <MButton
            v-if="status.brew"
            variant="primary"
            :disabled="!!busy"
            data-test="vmnet-install"
            @click="installBinary"
          >
            {{ busy === 'install' ? 'Installing… (about a minute)' : 'Install socket_vmnet' }}
          </MButton>
          <span v-else class="tab__hint">
            Install <a href="https://brew.sh" target="_blank" rel="noreferrer">Homebrew</a> first,
            then come back here.
          </span>
        </div>
      </section>

      <section class="prefs__section" aria-live="polite">
        <h3 class="tab__label">Networks</h3>
        <ul class="net-list" data-test="vmnet-rows">
          <li
            v-for="row in rows"
            :key="row.key"
            class="net-row"
            :class="{ 'net-row--off': !row.available }"
            :data-test="`vmnet-row-${row.key}`"
          >
            <MToggle
              :model-value="wanted(row.key)"
              :aria-label="row.title"
              :disabled="!row.available || !binaryReady || !!busy"
              @update:model-value="setWanted(row.key, $event)"
            />
            <div class="net-row__text">
              <span class="net-row__title">{{ row.title }}</span>
              <span class="tab__hint">{{ row.detail }}</span>
            </div>
            <MBadge v-if="row.installed" :tone="row.running ? 'success' : 'warning'">
              {{ row.running ? 'Running' : 'Not answering' }}
            </MBadge>
          </li>
        </ul>
        <div class="prefs__actions">
          <MButton
            variant="primary"
            :disabled="!changed || !!busy"
            data-test="vmnet-apply"
            @click="applyWanted"
          >
            {{ busy === 'apply' ? 'Waiting for your password…' : 'Apply changes' }}
          </MButton>
          <MButton v-if="changed && !busy" variant="ghost" data-test="vmnet-revert" @click="reset">
            Revert
          </MButton>
          <MButton
            variant="ghost"
            :disabled="loading || !!busy"
            data-test="vmnet-refresh"
            @click="load"
          >
            <template #icon><RefreshCw /></template>
            Check again
          </MButton>
        </div>
        <span v-if="changed" class="tab__hint">macOS will ask for your password.</span>
        <p v-if="notice" class="tab__hint" data-test="vmnet-notice">{{ notice }}</p>
      </section>

      <section v-if="status.daemons.length" class="prefs__section">
        <h3 class="tab__label">Remove</h3>
        <span class="tab__hint">
          Stops every network above and removes socket_vmnet's copy and its launch daemons from this
          Mac. VMs using them won't start until you set them up again.
        </span>
        <div class="prefs__actions">
          <MButton :disabled="!!busy" data-test="vmnet-remove" @click="confirmRemove = true">
            Remove all…
          </MButton>
        </div>
      </section>
    </template>

    <p v-if="error" class="prefs__error" role="alert" data-test="vmnet-error">{{ error }}</p>

    <MConfirmDialog
      v-model:open="confirmRemove"
      title="Remove all networks?"
      message="VMs with a Shared or Bridged card won't start until you set the network up again."
      confirm-label="Remove"
      danger
      @confirm="remove"
    />
  </div>
</template>

<script lang="ts">
import { defineComponent } from 'vue'
import { mapActions, mapState } from 'pinia'
import { CircleHelp, RefreshCw } from 'lucide-vue-next'
import type { VmnetDesired } from '../../bindings'
import { sameDesired, useNetworkStore } from '../../stores/network'
import MBadge from '../ui/MBadge.vue'
import MButton from '../ui/MButton.vue'
import MConfirmDialog from '../ui/MConfirmDialog.vue'
import MToggle from '../ui/MToggle.vue'
import MTooltip from '../ui/MTooltip.vue'

/** Preferences → Network: the Shared network and Bridged networks, set up with one password. */
export default defineComponent({
  name: 'NetworkPrefs',
  components: { CircleHelp, MBadge, MButton, MConfirmDialog, MToggle, MTooltip, RefreshCw },
  data() {
    return {
      /** The switches' state; applied together so one password dialog covers every change. */
      want: { shared: false, bridged: [] } as VmnetDesired,
      confirmRemove: false,
    }
  },
  computed: {
    ...mapState(useNetworkStore, [
      'status',
      'loading',
      'busy',
      'error',
      'notice',
      'rows',
      'installed',
      'binaryReady',
    ]),
    changed(): boolean {
      return !sameDesired(this.want, this.installed)
    },
    binaryText(): string {
      const s = this.status
      if (!s) return ''
      if (s.installed_version)
        return `Version ${s.installed_version} is set up and runs as root from a protected folder.`
      if (s.homebrew_version)
        return `Version ${s.homebrew_version} found in Homebrew. Turning a network on copies it to a protected folder.`
      return 'Not installed. Jellybean installs it with Homebrew (no password needed for this step).'
    },
  },
  watch: {
    /** After every load or change, the switches show what is installed. */
    installed: {
      handler() {
        this.reset()
      },
      immediate: true,
    },
  },
  mounted() {
    void this.load()
  },
  methods: {
    ...mapActions(useNetworkStore, ['load', 'apply', 'removeAll', 'installBinary']),
    wanted(key: string): boolean {
      return key === 'shared' ? this.want.shared : this.want.bridged.includes(key)
    },
    setWanted(key: string, on: boolean) {
      if (key === 'shared') this.want.shared = on
      else if (on) this.want.bridged = [...new Set([...this.want.bridged, key])]
      else this.want.bridged = this.want.bridged.filter((i) => i !== key)
    },
    reset() {
      this.want = { shared: this.installed.shared, bridged: [...this.installed.bridged] }
    },
    async applyWanted() {
      await this.apply({ shared: this.want.shared, bridged: [...this.want.bridged] })
    },
    async remove() {
      this.confirmRemove = false
      await this.removeAll()
    },
  },
})
</script>

<style src="../settings/tabs/tab.css" scoped></style>
<style src="./prefs.css" scoped></style>
<style scoped>
.net-help {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}
.net-help__icon {
  display: inline-flex;
  padding: 0;
  border: none;
  border-radius: var(--radius-full);
  background: none;
  color: var(--text-muted);
  cursor: help;
}
.net-help__icon:hover,
.net-help__icon:focus-visible {
  color: var(--text);
}
.net-help__icon svg {
  width: 16px;
  height: 16px;
}
.net-help__text p {
  margin: 0 0 var(--space-2);
}
.net-help__text p:last-child {
  margin-bottom: 0;
}
.net-list {
  display: flex;
  flex-direction: column;
  margin: 0;
  padding: 0;
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  list-style: none;
}
.net-row {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  padding: var(--space-3) var(--space-4);
}
.net-row + .net-row {
  border-top: 1px solid var(--border);
}
.net-row--off .net-row__title {
  color: var(--text-muted);
}
.net-row__text {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}
.net-row__title {
  font-weight: var(--weight-medium);
}
</style>
