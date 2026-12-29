import { defineConfig } from '@playwright/test'
export default defineConfig({
  testDir: 'specs',
  workers: 1,
  timeout: 60000,
  expect: { timeout: 12000 },
  use: {
    baseURL: process.env.JUSTRITE_URL || 'http://127.0.0.1:3599',
    headless: true,
    launchOptions: { executablePath: process.env.CHROMIUM_PATH },
    screenshot: 'only-on-failure',
  },
})
