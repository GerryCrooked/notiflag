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

// Click tests of 0.11.0-rc.2 and of the new web UI: the desktops say "Entwarnung" after the all-clear, and the
// preview beside the form shows the message being written, never what is or was on the desks.
test('after the all-clear: the word for the desktops, and nothing of it in the preview', async ({ page, api, playwright, request }) => {
  for (const i of (await (await api.get('/api/admin/incidents')).json()).incidents) await api.delete('/api/admin/incidents/' + i.id);
  const client = await playwright.request.newContext({
    baseURL: process.env.UI_TEST_BASE,
    extraHTTPHeaders: { Authorization: 'Bearer ' + process.env.UI_TEST_CLIENT },
  });
  expect((await client.get('/api/client/state?user=vorschau&computer=PC-VORSCHAU-01&version=0.11.0')).ok()).toBeTruthy();
  expect((await client.post('/api/client/alarm', { data: { user: 'vorschau', computer: 'PC-VORSCHAU-01' } })).ok()).toBeTruthy();
  const state = await (await client.get('/api/client/state?user=other&computer=PC-OTHER-01&version=0.11.0')).json();
  expect(state.display.labels.all_clear).toBe('Entwarnung');
  await client.dispose();

  await signIn(page);
  await page.goto('/#incidents');
  await page.reload();
  const alarm = page.locator('#tab-incidents .item', { hasText: 'vorschau' });
  await alarm.getByRole('button', { name: 'Entwarnen' }).click();
  await expect(page.locator('#history .item', { hasText: 'vorschau' })).toContainText('entwarnt');
  await page.locator('#messageNew').click();
  await expect(page.locator('#preview')).toBeHidden(); // nothing runs, nothing is written yet
  await expect(page.locator('#stage')).toContainText('Gerade läuft nichts, auf den PCs ist keine Leiste zu sehen.');
  await page.locator('#iTitle').fill('Klicktest Vorschau');
  await expect(page.locator('#preview')).toHaveText('Störung: Klicktest Vorschau');
  await expect(page.locator('#stage')).toContainText('Niemand sieht es, bevor du sendest.');
  await checkPage(page, request, 'preview after the all-clear');
});

// Called off before it began: no desktop ever showed it, so the preview must not say "Behoben" either.
test('a planned message that is called off never appears on the bar', async ({ page, api }) => {
  for (const i of (await (await api.get('/api/admin/incidents')).json()).incidents) await api.delete('/api/admin/incidents/' + i.id);
  const starts_at = Math.floor(Date.now() / 1000) + 3600;
  expect((await api.post('/api/admin/incidents', { data: { title: 'Klicktest Wartung', severity: 'info', starts_at } })).ok()).toBeTruthy();
  await signIn(page);
  await page.goto('/#incidents');
  await page.reload();
  const item = page.locator('#tab-incidents .item', { hasText: 'Klicktest Wartung' });
  await expect(page.locator('#planned .item')).toHaveCount(1);
  await expect(page.locator('#homeTitle')).toHaveText('Alles ruhig'); // planned is not on screen
  await expect(item.getByRole('button', { name: 'Als behoben markieren' })).toHaveCount(0);
  await item.getByRole('button', { name: 'Absagen' }).click();
  await expect(page.locator('#history .item.done', { hasText: 'Klicktest Wartung' })).toContainText('abgesagt');
  await expect(page.locator('#history .item.done', { hasText: 'Klicktest Wartung' })).not.toContainText('behoben');
  await expect(page.locator('#plannedCard')).toBeHidden();
  await expect(page.locator('#homeTitle')).toHaveText('Alles ruhig');
});
