import { afterEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'

const commands = vi.hoisted(() => ({
  listVms: vi.fn(),
  vmDrives: vi.fn().mockResolvedValue([]),
  startVm: vi.fn().mockResolvedValue(null),
  shutdownVm: vi.fn(),
  pauseVm: vi.fn().mockResolvedValue(null),
  resumeVm: vi.fn().mockResolvedValue(null),
  resetVm: vi.fn().mockResolvedValue(null),
  killVm: vi.fn().mockResolvedValue(null),
}))
vi.mock('../bindings', () => ({ commands }))

import VmHero from '../components/detail/VmHero.vue'
import VmDetailView from '../views/VmDetailView.vue'
import { useLibraryStore } from '../stores/library'
import { useRunnerStore } from '../stores/runner'
import { useToastsStore } from '../stores/toasts'

describe('VmHero', () => {
  const base = { name: 'Alpine', arch: 'aarch64' as const, os: 'linux' as const }

  it('shows a play button when stopped and a stop button when running', async () => {
    const stopped = mount(VmHero, { props: { ...base, state: 'stopped' } })
    expect(stopped.get('[data-test="hero-power"]').attributes('aria-label')).toBe('Start Alpine')
    expect(stopped.get('[data-test="hero-state"]').text()).toContain('Stopped')
    expect(stopped.find('[data-test="hero-force-stop"]').exists()).toBe(false)
    expect(stopped.classes()).toContain('hero--arm')
    await stopped.get('[data-test="hero-power"]').trigger('click')
    expect(stopped.emitted('start')).toHaveLength(1)

    const running = mount(VmHero, { props: { ...base, state: 'running', detail: 'Native · HVF' } })
    const power = running.get('[data-test="hero-power"]')
    expect(power.attributes('aria-label')).toBe('Shut down Alpine')
    expect(running.get('[data-test="hero-state"]').text()).toContain('Native · HVF')
    await power.trigger('click')
    await running.get('[data-test="hero-pause"]').trigger('click')
    await running.get('[data-test="hero-reset"]').trigger('click')
    await running.get('[data-test="hero-force-stop"]').trigger('click')
    expect(Object.keys(running.emitted())).toEqual(
      expect.arrayContaining(['stop', 'pause', 'reset', 'force-stop']),
    )
  })

  it('disables the power button while starting and offers Resume when paused', () => {
    const starting = mount(VmHero, { props: { ...base, state: 'starting' } })
    expect(starting.get('[data-test="hero-power"]').attributes('disabled')).toBeDefined()
    expect(starting.find('.hero__spinner').exists()).toBe(true)
    const paused = mount(VmHero, { props: { ...base, state: 'paused', forceStopSuggested: true } })
    expect(paused.find('[data-test="hero-resume"]').exists()).toBe(true)
    expect(paused.find('[data-test="hero-pause"]').exists()).toBe(false)
    expect(paused.get('[data-test="hero-force-stop"]').classes()).toContain('m-button--danger')
  })
})

function cfg(id: string, name: string) {
  return {
    path: `/l/${id}`,
    folder_name: name,
    error: null,
    last_used: null,
    config: {
      id,
      name,
      arch: 'x86_64',
      os: 'linux',
      icon: null,
      notes: '',
      drives: [],
      system: {
        machine: 'q35',
        cpu_model: 'max',
        cores: 2,
        memory_mib: 2048,
        firmware: 'uefi',
        accel_pref: 'auto',
      },
      network: { mode: 'user', nic_model: 'virtio-net-pci', mac: '', port_forwards: [] },
      display: { device: 'virtio-vga', vnc: false },
      shared_dirs: [],
    },
  }
}

async function mountDetail(id = 'a') {
  const pinia = createPinia()
  setActivePinia(pinia)
  commands.listVms.mockResolvedValue([cfg('a', 'Debian')])
  await useLibraryStore().ensureLoaded()
  const w = mount(VmDetailView, {
    props: { id },
    global: { plugins: [pinia] },
    attachTo: document.body,
  })
  await flushPromises()
  return w
}

describe('VmDetailView', () => {
  afterEach(() => {
    document.body.innerHTML = ''
  })

  it('starts the VM from the hero and reports failures as toasts', async () => {
    const w = await mountDetail()
    await w.get('[data-test="hero-power"]').trigger('click')
    expect(commands.startVm).toHaveBeenCalledWith('a')
    await flushPromises()
    commands.startVm.mockRejectedValueOnce({ kind: 'Busy', message: 'already running' })
    await w.get('[data-test="hero-power"]').trigger('click')
    await flushPromises()
    expect(useToastsStore().items[0]).toMatchObject({
      kind: 'error',
      title: 'Could not start Debian',
    })
    w.unmount()
  })

  it('suggests force stop after a shutdown timeout and asks before force stopping', async () => {
    const w = await mountDetail()
    useRunnerStore().apply({
      id: 'a',
      state: { state: 'running' },
      accel: { accel: 'tcg', native: false, reason: 'x86 on ARM' },
    })
    await flushPromises()
    expect(w.get('[data-test="hero-state"]').text()).toContain('Emulated · TCG')
    commands.shutdownVm.mockResolvedValueOnce('timed_out')
    await w.get('[data-test="hero-power"]').trigger('click')
    await flushPromises()
    expect(w.get('[data-test="hero-force-stop"]').classes()).toContain('m-button--danger')
    expect(useToastsStore().items[0]?.kind).toBe('warning')

    await w.get('[data-test="hero-force-stop"]').trigger('click')
    const confirm = Array.from(document.querySelectorAll('.m-dialog__footer button')).find((b) =>
      b.textContent?.includes('Force Stop'),
    ) as HTMLButtonElement
    confirm.click()
    await flushPromises()
    expect(commands.killVm).toHaveBeenCalledWith('a')
    w.unmount()
  })

  it('says so when the VM does not exist', async () => {
    const w = await mountDetail('nope')
    expect(w.text()).toContain('VM not found')
    w.unmount()
  })
})
