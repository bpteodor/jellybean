import { defineConfig, devices } from '@playwright/test'

// End-to-end tests of the UI in WebKit (the engine of the macOS webview), against the Vite
// dev server with a fake backend (e2e/fake-backend.js). Run with `npm run e2e`.
const PORT = 1430

export default defineConfig({
  testDir: 'e2e',
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  reporter: 'list',
  use: {
    baseURL: `http://localhost:${PORT}`,
    trace: 'retain-on-failure',
    testIdAttribute: 'data-test',
  },
  projects: [
    {
      name: 'webkit',
      use: { ...devices['Desktop Safari'], viewport: { width: 1200, height: 800 } },
    },
  ],
  webServer: {
    command: `npx vite ui --port ${PORT} --strictPort`,
    url: `http://localhost:${PORT}`,
    reuseExistingServer: !process.env.CI,
    timeout: 60_000,
  },
})
