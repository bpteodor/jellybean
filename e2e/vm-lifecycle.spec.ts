import { expect, test } from '@playwright/test'
import { backend, openApp } from './app'

test('create a VM with the wizard, edit its settings, then move it to the Trash', async ({
  page,
}) => {
  await openApp(page)

  // Create: Virtualize → Linux → no boot media → defaults → name it.
  await page.getByTestId('create-first').click()
  const wizard = page.getByRole('dialog', { name: /New VM/ })
  await expect(wizard).toBeVisible()
  await page.getByTestId('mode-virtualize').click()
  await page.getByTestId('wizard-next').click()
  await page.getByTestId('os-linux').click()
  await page.getByTestId('wizard-next').click()
  await page.getByTestId('boot-none').click()
  while (!(await page.getByTestId('wizard-create').isVisible())) {
    await page.getByTestId('wizard-next').click()
  }
  const name = page.getByTestId('summary-name').getByRole('textbox')
  await name.fill('E2E Debian')
  await page.getByTestId('wizard-create').click()

  await expect(wizard).toBeHidden()
  const ready = page.getByRole('dialog', { name: 'E2E Debian is ready' })
  await ready.getByRole('button', { name: 'Not now' }).click()
  await expect(ready).toBeHidden()
  await expect(page).toHaveURL(/\/vm\//)
  const sidebar = page.getByRole('listbox', { name: 'Virtual machines' })
  await expect(sidebar.getByRole('option', { name: /E2E Debian/ })).toBeVisible()
  let state = await backend(page)
  expect(state.calls.some((c) => c.cmd === 'create_vm_from')).toBe(true)
  const id = state.vms[0]!.config!.id

  // Edit: Settings tab → 2 cores and a new name → Save.
  await page.getByRole('tab', { name: 'Settings' }).click()
  const panel = page.getByTestId('settings-panel')
  await panel.getByTestId('set-name').getByRole('textbox').fill('E2E Debian 2')
  await panel.getByRole('tab', { name: 'System' }).click()
  const cores = panel.getByTestId('set-cores').getByRole('slider')
  await cores.focus()
  await cores.press('Home')
  await cores.press('ArrowRight')
  await panel.getByTestId('settings-save').click()
  await expect(sidebar.getByRole('option', { name: /E2E Debian 2/ })).toBeVisible()
  state = await backend(page)
  expect(state.vms[0]!.config!.name).toBe('E2E Debian 2')
  expect(state.vms[0]!.config!.system.cores).toBe(2)

  // Delete: context menu → Move to Trash… → confirm.
  await sidebar.getByRole('option', { name: /E2E Debian 2/ }).click({ button: 'right' })
  await page.getByRole('menuitem', { name: 'Move to Trash…' }).click()
  const confirm = page.getByRole('dialog', { name: 'Move “E2E Debian 2” to the Trash?' })
  await confirm.getByRole('button', { name: 'Move to Trash' }).click()
  await expect(page.getByRole('heading', { name: 'Create your first VM' })).toBeVisible()
  state = await backend(page)
  expect(state.deleted).toEqual([id])
  expect(state.unknown).toEqual([])
})
