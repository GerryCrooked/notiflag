// The service provider is mentioned only on a server that is set up with a hub.
const { test, expect, signIn, checkPage } = require('./fixtures');

const PAGES = ['incidents', 'incidents/new', 'monitoring', 'rules/monitoring', 'rules/alarm', 'deploy/overview', 'deploy/groups', 'deploy/install',
  ...['look', 'bar', 'offline', 'alarm', 'links', 'backup'].map((s) => 'settings/' + s)];
const HINTS = ['teams_hint', 'drafts_hint', 'alarm_fallback_hint'];

test('without a hub nothing mentions the service provider', async ({ page }) => {
  await signIn(page);
  for (const at of PAGES) {
    await page.goto('/#' + at);
    await page.reload();
    await expect(page.locator('#tab-' + at.split('/')[0])).toBeVisible();
    await page.waitForLoadState('networkidle');
    // Closed sections and what is hidden for now count as well, except what belongs to the hub alone.
    const texts = await page.evaluate(() => [...document.querySelectorAll('main *, section *')]
      .filter((el) => !el.closest('#sHubBox, #tSharedBox, option') && !el.children.length && /Dienstleister/.test(el.textContent)).map((el) => el.textContent));
    expect(texts, at).toEqual([]);
    for (const id of ['#sHubBox', '#tSharedBox']) await expect(page.locator(id)).toBeHidden();
  }
});

test('with a hub the choices and hints about the service provider are there', async ({ page, request }) => {
  await page.route('**/api/meta', async (route) => {
    const r = await route.fetch();
    await route.fulfill({ response: r, json: { ...(await r.json()), uplink: true } });
  });
  // A lost connection does not take the choices away: the page says what is wrong.
  await page.route('**/api/admin/uplink', (route) => route.fulfill({ json: { last_ok: null, last_error: 'timeout', now: 0 } }));
  await signIn(page);
  await page.goto('/#deploy/groups');
  await page.reload();
  await expect(page.locator('#tSharedBox')).toBeVisible();
  for (const key of HINTS) await expect(page.locator(`[data-i18n="${key}"]`)).toContainText('Dienstleister');
  await checkPage(page, request, 'groups with a hub');
  await page.locator('#nav [data-tab="settings"]').click();
  await page.locator('#settingsNav [data-sub="links"]').click();
  await expect(page.locator('#settingsNav [data-sub="links"]')).toContainText('Dienstleister');
  await expect(page.locator('#sHubMessages')).toBeVisible();
  await expect(page.locator('#sHubStatus')).toHaveText('Keine Verbindung zum Dienstleister: timeout');
  await page.unrouteAll({ behavior: 'ignoreErrors' });
});
