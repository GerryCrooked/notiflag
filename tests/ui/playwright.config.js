// Click tests of the web UI: a fresh server with an empty database, German UI, one browser.
// Run: npm ci && npx playwright install chromium && npx playwright test (see README.md).
const { defineConfig } = require('@playwright/test');

const port = Number(process.env.UI_TEST_PORT || 18190);
process.env.UI_TEST_BASE = `http://127.0.0.1:${port}`;
// Test tokens only: the server lives as long as the test run.
process.env.UI_TEST_ADMIN = 'ui-test-admin-token-0123456789abcdef0123';
const client = 'ui-test-client-token-0123456789abcdef012';
process.env.UI_TEST_CLIENT = client;

module.exports = defineConfig({
  testDir: '.',
  testMatch: '*.spec.js',
  // One server, one database: tests run one after another and each starts with empty rule lists.
  workers: 1,
  fullyParallel: false,
  forbidOnly: !!process.env.CI,
  retries: 0,
  timeout: 60_000,
  reporter: process.env.CI ? [['list'], ['html', { open: 'never' }]] : 'list',
  globalSetup: require.resolve('./setup.js'),
  use: {
    baseURL: process.env.UI_TEST_BASE,
    locale: 'de-DE',
    viewport: { width: 1440, height: 1000 },
    screenshot: 'only-on-failure',
    trace: 'retain-on-failure',
    acceptDownloads: true,
    // A browser of the system instead of Playwright's own, e.g. CHROMIUM_PATH=/usr/bin/chromium.
    launchOptions: process.env.CHROMIUM_PATH ? { executablePath: process.env.CHROMIUM_PATH } : {},
  },
  webServer: {
    command: 'sh server.sh',
    url: `${process.env.UI_TEST_BASE}/health`,
    reuseExistingServer: false,
    timeout: 30_000,
    env: {
      LISTEN_ADDR: `127.0.0.1:${port}`,
      ADMIN_TOKEN: process.env.UI_TEST_ADMIN,
      CLIENT_TOKEN: client,
    },
  },
});
