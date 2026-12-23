import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { expect, type Page } from '@playwright/test'

const here = (name: string) => fileURLToPath(new URL(name, import.meta.url))
const FIXTURES = readFileSync(here('./fixtures.json'), 'utf8')
const BACKEND = readFileSync(here('./fake-backend.js'), 'utf8')

/** What the fake backend recorded (see fake-backend.js). */
export interface E2eState {
  vms: { config: { id: string; name: string; system: { cores: number } } | null }[]
  calls: { cmd: string; args: Record<string, unknown> }[]
  unknown: string[]
  deleted: string[]
}

/** Opens the app with an empty fake library. */
export async function openApp(page: Page) {
  // One script, so the fixtures exist before the backend reads them.
  await page.addInitScript({ content: `window.__E2E_FIXTURES__ = ${FIXTURES};\n${BACKEND}` })
  await page.goto('/')
  await expect(page.getByRole('heading', { name: 'Create your first VM' })).toBeVisible()
}

export function backend(page: Page): Promise<E2eState> {
  return page.evaluate(() => (window as unknown as { __E2E__: E2eState }).__E2E__)
}
