import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { a11yViolations } from './a11y'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'

const commands = vi.hoisted(() => ({
  vmPreset: vi.fn(),
  hostInfo: vi.fn(),
  listVms: vi.fn().mockResolvedValue([]),
  vmDrives: vi.fn().mockResolvedValue([]),
  createVmFrom: vi.fn(),
  startVm: vi.fn().mockResolvedValue(null),
}))
vi.mock('../bindings', () => ({ commands }))

import NewVmFlow from '../components/wizard/NewVmFlow.vue'
import { useOpsStore } from '../stores/ops'
import { useVmsStore } from '../stores/vms'
import { useWizardStore, WIZARD_STEPS } from '../stores/wizard'

function preset(arch: string, os: string) {
  return {
    config: {
      name: 'p',
      arch,
      os,
      system: { cores: 2, memory_mib: 2048, firmware: 'uefi' },
      drives: [
        { id: 'disk0', kind: 'disk', interface: 'virtio', path: 'disks/disk0.qcow2' },
        { id: 'cd0', kind: 'cdrom', interface: 'usb', path: null },
      ],
      shared_dirs: [],
    },
    disk_gib: 32,
  }
}

const entry = (name: string) => ({
  path: `/VMs/${name}.jellybean`,
  folder_name: name,
  config: { id: 'new-id', name },
})

async function readyWizard() {
  const w = useWizardStore()
  w.start()
  await w.chooseMode('virtualize')
  await w.chooseOs('linux')
  w.isoPath = '/isos/alpine.iso'
  w.goTo('summary')
  return w
}

beforeEach(async () => {
  setActivePinia(createPinia())
  commands.vmPreset.mockReset().mockImplementation(async (a: string, o: string) => preset(a, o))
  commands.createVmFrom.mockReset()
  commands.hostInfo.mockResolvedValue({
    host_arch: 'aarch64',
    guests: [],
    resources: { cpu_count: 8, memory_mib: 16384, disk_free_mib: 200 * 1024 },
  })
  await useVmsStore().loadHost()
})

afterEach(() => {
  document.body.innerHTML = ''
})

describe('wizard accessibility', () => {
  it('has no axe violations on any step', async () => {
    const w = await readyWizard()
    const flow = mount(NewVmFlow, { attachTo: document.body })
    await flushPromises()
    const found: string[] = []
    for (const step of WIZARD_STEPS) {
      w.goTo(step.id)
      await flushPromises()
      for (const v of await a11yViolations()) found.push(`${step.id}: ${v}`)
    }
    expect(found).toEqual([])
    flow.unmount()
  })
})

describe('wizard create', () => {
  it('sends the draft with the ISO, the shared folder and the disk source', async () => {
    const w = await readyWizard()
    w.sharedDir = { path: '/Users/me/src', readOnly: true }
    w.diskGib = 40
    let seenProgress: number | null = null
    commands.createVmFrom.mockImplementation(async (opId: string) => {
      useOpsStore().progress({ op_id: opId, percent: 42 })
      seenProgress = w.progress
      expect(w.creating).toBe(true)
      return entry('Linux ARM')
    })
    const created = await w.create()
    expect(created?.config?.name).toBe('Linux ARM')
    expect(seenProgress).toBe(42)
    expect(w.creating).toBe(false)
    const [, config, disk] = commands.createVmFrom.mock.calls[0]!
    expect(config.drives.find((d: { id: string }) => d.id === 'cd0').path).toBe('/isos/alpine.iso')
    expect(config.shared_dirs).toEqual([
      { host_path: '/Users/me/src', tag: 'share', read_only: true },
    ])
    expect(disk).toEqual({ kind: 'new', size_gib: 40 })
    expect(Object.keys(useOpsStore().ops)).toHaveLength(0) // cleaned up
  })

  it('imports a disk image instead of making a new disk', async () => {
    const w = await readyWizard()
    w.bootKind = 'import'
    w.importPath = '/vms/old.vmdk'
    commands.createVmFrom.mockResolvedValue(entry('Linux ARM'))
    await w.create()
    const [, config, disk] = commands.createVmFrom.mock.calls[0]!
    expect(disk).toEqual({ kind: 'import', path: '/vms/old.vmdk' })
    expect(config.drives.find((d: { id: string }) => d.id === 'cd0').path).toBeNull()
  })

  it('keeps the wizard open with the reason when creating fails', async () => {
    const w = await readyWizard()
    commands.createVmFrom.mockRejectedValue({ kind: 'NotFound', message: 'qemu-img was not found' })
    expect(await w.create()).toBeNull()
    expect(w.createError).toBe('qemu-img was not found')
    expect(w.open).toBe(true)
    expect(w.creating).toBe(false)
  })
})

describe('NewVmFlow', () => {
  it('creates, opens the new VM and offers to start it', async () => {
    await readyWizard()
    const router = createRouter({
      history: createMemoryHistory(),
      routes: [
        { path: '/', component: { template: '<div />' } },
        { path: '/vm/:id', component: { template: '<div />' } },
      ],
    })
    await router.push('/')
    commands.createVmFrom.mockResolvedValue(entry('Linux ARM'))
    const flow = mount(NewVmFlow, { global: { plugins: [router] }, attachTo: document.body })
    await flushPromises()
    const create = document.querySelector('[data-test="wizard-create"]') as HTMLButtonElement
    expect(create.disabled).toBe(false)
    create.click()
    await flushPromises()
    expect(useWizardStore().open).toBe(false)
    expect(router.currentRoute.value.path).toBe('/vm/new-id')
    expect(document.body.textContent).toContain('Linux ARM is ready')
    const start = [...document.querySelectorAll('button')].find(
      (b) => b.textContent?.trim() === 'Start now',
    )!
    start.click()
    await flushPromises()
    expect(commands.startVm).toHaveBeenCalledWith('new-id')
    flow.unmount()
  })
})
