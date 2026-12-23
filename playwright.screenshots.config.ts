import { defineConfig, devices } from '@playwright/test'

// README screenshots: `npm run screenshots` writes docs/img/*.png from a production build of
// the UI (no dev-only links) with the fake backend and sample VMs (e2e/screenshots.shot.ts).
const PORT = 1431

export default defineConfig({
  testDir: 'e2e',
  testMatch: '*.shot.ts',
  reporter: 'list',
  use: {
    baseURL: `http://localhost:${PORT}`,
    testIdAttribute: 'data-test',
  },
  projects: [
    {
      name: 'webkit',
      use: {
        ...devices['Desktop Safari'],
        viewport: { width: 1200, height: 780 },
        deviceScaleFactor: 2,
      },
    },
  ],
  webServer: {
    command: `npx vite build ui --outDir ../test-results/screenshots-dist --emptyOutDir && npx vite preview ui --outDir ../test-results/screenshots-dist --port ${PORT} --strictPort`,
    url: `http://localhost:${PORT}`,
    reuseExistingServer: false,
    timeout: 120_000,
  },
})
