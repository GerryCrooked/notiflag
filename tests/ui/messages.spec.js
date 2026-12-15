// Messages end as "Behoben", a silent alarm ends with the "Entwarnung": each has its own button and word.
const { test, expect, signIn, checkPage } = require('./fixtures');

test('a message is resolved, a silent alarm gets the all-clear', async ({ page, api, playwright, request }) => {
  expect((await api.post('/api/admin/incidents', { data: { title: 'Klicktest Drucker', severity: 'warning' } })).ok()).toBeTruthy();
  const client = await playwright.request.newContext({
    baseURL: process.env.UI_TEST_BASE,
    extraHTTPHeaders: { Authorization: 'Bearer ' + process.env.UI_TEST_CLIENT },
  });
  // The server only takes alarms from computers it has seen: the client checks in first.
  expect((await client.get('/api/client/state?user=klicktest&computer=PC-KLICKTEST-01&version=0.11.0')).ok()).toBeTruthy();
  const pressed = await client.post('/api/client/alarm', { data: { user: 'klicktest', computer: 'PC-KLICKTEST-01' } });
  expect(pressed.ok(), await pressed.text()).toBeTruthy();
  await client.dispose();

  await signIn(page);
  await page.goto('/#incidents');
  await page.reload();
  const printer = page.locator('#tab-incidents .item', { hasText: 'Klicktest Drucker' });
  const alarm = page.locator('#tab-incidents .item', { hasText: 'klicktest' }).filter({ hasNotText: 'Drucker' });
  await expect(printer.getByRole('button', { name: 'Als behoben markieren' })).toBeVisible();
  await expect(printer.getByRole('button', { name: 'Entwarnen' })).toHaveCount(0);
  await expect(alarm.getByRole('button', { name: 'Entwarnen' })).toBeVisible();
  await expect(alarm.getByRole('button', { name: 'Als behoben markieren' })).toHaveCount(0);
  await checkPage(page, request, 'open message and alarm');

  await printer.getByRole('button', { name: 'Als behoben markieren' }).click();
  await alarm.getByRole('button', { name: 'Entwarnen' }).click();
  const history = page.locator('#tab-incidents');
  await expect(history.locator('.item.done', { hasText: 'Klicktest Drucker' })).toContainText('behoben');
  await expect(history.locator('.item.done', { hasText: 'klicktest' }).filter({ hasNotText: 'Drucker' })).toContainText('entwarnt');
  await checkPage(page, request, 'after resolving');
});
