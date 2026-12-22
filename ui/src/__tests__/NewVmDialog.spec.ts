import { afterEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'

const commands = vi.hoisted(() => ({
  vmPreset: vi.fn(),
  createVm: vi.fn(),
  listVms: vi.fn().mockResolvedValue([]),
  vmDrives: vi.fn().mockResolvedValue([]),
}))
vi.mock('../bindings', () => ({ commands }))

import NewVmDialog from '../components/shell/NewVmDialog.vue'

function preset(arch: string, os: string) {
  return {
    config: { name: `${os}-${arch}`, arch, os, system: { cores: 2, memory_mib: 2048 }, drives: [] },
    disk_gib: os === 'windows' ? 64 : 32,
  }
}

async function mountDialog() {
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: '/', component: { template: '<p/>' } },
      { path: '/vm/:id', name: 'vm', component: { template: '<p/>' } },
    ],
  })
  await router.push('/')
  const w = mount(NewVmDialog, {
    props: { open: true },
    global: { plugins: [createPinia(), router] },
    attachTo: document.body,
  })
  await flushPromises()
  return { w, router }
}

const q = (sel: string) => document.querySelector(sel) as HTMLElement
const input = (sel: string) => q(`${sel} input, ${sel} select`) as HTMLInputElement

describe('NewVmDialog', () => {
  afterEach(() => {
    document.body.innerHTML = ''
  })

  it('creates a VM from the preset and opens it', async () => {
    commands.vmPreset.mockImplementation(async (arch: string, os: string) => preset(arch, os))
    commands.createVm.mockResolvedValue({ config: { id: 'new-id' } })
    const { w, router } = await mountDialog()
    expect(commands.vmPreset).toHaveBeenCalledWith('aarch64', 'linux')

    const os = input('[data-test="os"]') as unknown as HTMLSelectElement
    os.value = '1' // Windows
    os.dispatchEvent(new Event('change'))
    await flushPromises()
    expect(commands.vmPreset).toHaveBeenLastCalledWith('aarch64', 'windows')
    expect(input('[data-test="disk"]').value).toBe('64')

    const name = input('[data-test="name"]')
    name.value = 'Win'
    name.dispatchEvent(new Event('input'))
    ;(q('[data-test="create-form"]') as HTMLFormElement).requestSubmit()
    await flushPromises()
    const [config, disk] = commands.createVm.mock.calls[0]!
    expect(config).toMatchObject({ name: 'Win', os: 'windows', system: { cores: 2 } })
    expect(disk).toEqual({ size_gib: 64 })
    expect(w.emitted('update:open')).toEqual([[false]])
    expect(router.currentRoute.value.path).toBe('/vm/new-id')
  })

  it('shows backend errors in the form and cancels', async () => {
    commands.vmPreset.mockImplementation(async (arch: string, os: string) => preset(arch, os))
    commands.createVm.mockRejectedValue({ kind: 'InvalidConfig', message: 'Too much memory' })
    const { w } = await mountDialog()
    ;(q('[data-test="create-form"]') as HTMLFormElement).requestSubmit()
    await flushPromises()
    expect(q('[data-test="create-error"]').textContent).toBe('Too much memory')
    q('[data-test="cancel"]').click()
    expect(w.emitted('update:open')).toEqual([[false]])
  })
})
