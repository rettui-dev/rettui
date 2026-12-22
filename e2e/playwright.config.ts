import { defineConfig } from '@playwright/test';

// Every test starts its own rettui (see support/rettui.ts), so they need no
// shared server and can run side by side.
export default defineConfig({
  testDir: './tests',
  fullyParallel: true,
  forbidOnly: !!process.env['CI'],
  // A race is a bug to fix, not to retry.
  retries: 0,
  timeout: 90_000,
  expect: { timeout: 15_000 },
  reporter: 'list',
  use: {
    trace: 'off',
    screenshot: 'only-on-failure',
    // A Chromium other than the one this Playwright version downloads.
    launchOptions: process.env['RETTUI_E2E_CHROMIUM'] ? { executablePath: process.env['RETTUI_E2E_CHROMIUM'] } : {},
  },
});
