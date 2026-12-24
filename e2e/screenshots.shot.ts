// Takes the README and manual screenshots (see playwright.screenshots.config.ts). Not part of the checks.
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { expect, test } from '@playwright/test'

const here = (name: string) => fileURLToPath(new URL(name, import.meta.url))
const FIXTURES = readFileSync(here('./fixtures.json'), 'utf8')
const BACKEND = readFileSync(here('./fake-backend.js'), 'utf8')
const out = (name: string) => fileURLToPath(new URL(`../docs/img/${name}`, import.meta.url))

// Sample library: [preset, name, run state, accel].
const SAMPLES = [
  ['aarch64-linux', 'Alpine ARM', 'running', { accel: 'hvf', native: true, reason: '' }],
  ['x86_64-linux', 'Debian 13', 'stopped', null],
  ['x86_64-other', 'FreeBSD', 'paused', { accel: 'tcg', native: false, reason: '' }],
  ['aarch64-windows', 'Windows 11 on ARM', 'stopped', null],
] as const

// Runs in the page after the fake backend: fills its library and fixes the run states.
const SEED = `;(() => {
  const f = window.__E2E_FIXTURES__, s = window.__E2E__, samples = ${JSON.stringify(SAMPLES)}
  const LIB = '/Users/me/Library/Application Support/Jellybean/VMs'
  const states = []
  samples.forEach(([preset, name, state, accel], i) => {
    const config = JSON.parse(JSON.stringify(f.presets[preset]))
    config.id = '00000000-0000-4000-8000-00000000000' + i
    config.name = name
    if (name === 'Debian 13') {
      config.networks[0].port_forwards = [{ protocol: 'tcp', host_port: 2222, guest_port: 22 }]
      config.networks.push({ mode: 'vmnet_bridged', nic_model: 'virtio-net-pci',
        mac: '52:54:00:3e:91:0c', port_forwards: [], bridge_interface: 'en0' })
    }
    s.vms.push({ path: LIB + '/' + name + '.jellybean', folder_name: name, config,
      error: null, last_used: null, external: false })
    states.push({ id: config.id, state: { state }, accel })
  })
  s.overrides.get_vm_states = states
  s.overrides.app_version = '0.1.0'
})()`

test('README screenshots', async ({ page }) => {
  await page.addInitScript({
    content: `window.__E2E_FIXTURES__ = ${FIXTURES};\n${BACKEND}\n${SEED}`,
  })
  await page.goto('/')
  const sidebar = page.getByRole('listbox', { name: 'Virtual machines' })
  await sidebar.getByRole('option', { name: /Alpine ARM/ }).click()
  await expect(page).toHaveURL(/\/vm\//)
  await expect(page.getByRole('tab', { name: 'Overview' })).toBeVisible()
  await page.mouse.move(0, 0)
  await page.waitForTimeout(500)
  await page.screenshot({ path: out('main-window.png') })

  await sidebar.getByRole('option', { name: /Debian 13/ }).click()
  await page.getByRole('tab', { name: 'Settings' }).click()
  const panel = page.getByTestId('settings-panel')
  await panel.getByRole('tab', { name: 'System' }).click()
  await page.mouse.move(0, 0)
  await page.waitForTimeout(500)
  await panel.screenshot({ path: out('vm-settings.png') })

  // Taller window so both network cards fit without scrolling.
  await page.setViewportSize({ width: 1200, height: 1500 })
  await panel.getByRole('tab', { name: 'Network' }).click()
  await page.mouse.move(0, 0)
  await page.waitForTimeout(500)
  await panel.screenshot({ path: out('vm-network.png') })
  await page.setViewportSize({ width: 1200, height: 780 })

  await page.getByTestId('tb-new').click()
  const wizard = page.getByTestId('wizard')
  await expect(wizard).toBeVisible()
  await page.mouse.move(0, 0)
  await page.waitForTimeout(500)
  await page.getByRole('dialog').screenshot({ path: out('new-vm.png') })
  await page.keyboard.press('Escape')
  await expect(wizard).toBeHidden()

  await page.getByTestId('open-prefs').click()
  const prefs = page.getByRole('dialog', { name: 'Preferences' })
  await expect(prefs).toBeVisible()
  await prefs.getByRole('tab', { name: 'Network' }).click()
  await page.mouse.move(0, 0)
  await page.waitForTimeout(500)
  await prefs.screenshot({ path: out('prefs-network.png') })
})
