// The start page (step 7 of the new web UI): in words what is going on, a silent alarm on top, what is on
// the desks, what waits for somebody, what is over; and the first steps of a new server.
const { test, expect, signIn, checkPage } = require('./fixtures');

const clear = async (api) => { for (const i of (await (await api.get('/api/admin/incidents')).json()).incidents) await api.delete('/api/admin/incidents/' + i.id); };
const send = async (api, data) => expect((await api.post('/api/admin/incidents', { data })).ok()).toBeTruthy();
const source = async (api, name, unmatched) => {
  const r = await api.post('/api/admin/integrations', { data: { name, unmatched, delay_seconds: 0, targets: [] } });
  expect(r.ok(), await r.text()).toBeTruthy();
  const { token, integration } = await r.json();
  return { id: integration.id, event: async (status, service) => expect((await api.post('/api/hooks/' + token, { data: { status, host: 'srv-klicktest', service, message: 'Klicktest Text' } })).ok()).toBeTruthy() };
};

test('what is going on, from the alarm on top to what is over', async ({ page, api, playwright, request }) => {
  await clear(api);
  const loud = await source(api, 'Klicktest Laut', 'publish'), held = await source(api, 'Klicktest Still', 'draft');
  const client = await playwright.request.newContext({ baseURL: process.env.UI_TEST_BASE, extraHTTPHeaders: { Authorization: 'Bearer ' + process.env.UI_TEST_CLIENT } });
  try {
    await signIn(page);
    await page.goto('/#incidents');
    const title = page.locator('#homeTitle'), sources = page.locator('#homeSources');
    await expect(title).toHaveText('Alles ruhig');
    await expect(sources).toContainText('Klicktest Laut: noch nichts eingegangen');
    await expect(page.locator('#active')).toHaveText('Gerade läuft keine Meldung.');
    await expect(page.locator('#draftCard')).toBeHidden();
    await loud.event('problem', 'Mail');
    await held.event('problem', 'Platte');
    await page.reload();
    await expect(title).toHaveText(/^Eine \S+ läuft und eine Freigabe wartet auf dich$/);
    await expect(sources).toContainText(/Klicktest Laut: letzter Eingang \d\d:\d\d/);
    const live = page.locator('#active .item'), wait = page.locator('#drafts .item');
    await expect(live).toHaveCount(1);
    await expect(live).toContainText('Endet von selbst, sobald Klicktest Laut Entwarnung gibt.');
    await expect(live).toContainText('Klicktest Laut (Monitoring)');
    await expect(live).toContainText('an Alle');
    // By hand: nothing ends it but somebody.
    await send(api, { title: 'Klicktest von Hand', severity: 'info' });
    await expect(live).toHaveCount(2, { timeout: 10_000 });
    await expect(live.filter({ hasText: 'Klicktest von Hand' })).not.toContainText('Endet von selbst');
    await expect(title).toHaveText(/^2 Meldungen laufen und eine Freigabe wartet auf dich$/);
    await checkPage(page, request, 'start page');
    // An alarm: on top, in the full width.
    expect((await client.get('/api/client/state?user=klicktest&computer=PC-KLICKTEST-07&version=0.13.0')).ok()).toBeTruthy();
    expect((await client.post('/api/client/alarm', { data: { user: 'klicktest', computer: 'PC-KLICKTEST-07' } })).ok()).toBeTruthy();
    const alarm = page.locator('#alarms .item');
    await expect(alarm).toHaveCount(1, { timeout: 10_000 });
    await expect(title).toHaveText(/^Ein stiller Alarm ist offen, 2 Meldungen laufen und eine Freigabe wartet auf dich$/);
    expect((await alarm.boundingBox()).y).toBeLessThan((await live.first().boundingBox()).y);
    await checkPage(page, request, 'start page with an alarm');
    await alarm.getByRole('button', { name: 'Ich kümmere mich' }).click();
    await expect(alarm).toContainText('kümmert sich');
    await expect(alarm.getByRole('button')).toHaveText(['Entwarnen']);
    await alarm.getByRole('button', { name: 'Entwarnen' }).click();
    await expect(alarm).toHaveCount(0);
    await expect(title).toBeFocused(); // the button is gone
    // Discarding asks; the monitoring ends its own message.
    page.removeAllListeners('dialog');
    page.once('dialog', async (d) => { expect(d.message()).toContain('verwerfen? Niemand sieht diese Meldung.'); await d.dismiss(); });
    await wait.getByRole('button', { name: 'Verwerfen' }).click();
    await expect(wait).toHaveCount(1);
    page.once('dialog', (d) => d.accept());
    await wait.getByRole('button', { name: 'Verwerfen' }).click();
    await expect(page.locator('#draftCard')).toBeHidden();
    await loud.event('ok', 'Mail');
    await expect(live).toHaveCount(1, { timeout: 10_000 });
    await expect(page.locator('#history .item', { hasText: 'Mail' })).toContainText('behoben');
  } finally {
    await client.dispose();
    for (const s of [loud, held]) await api.delete('/api/admin/integrations/' + s.id);
    await clear(api);
  }
});

test('the page brings itself up to date and keeps the focus', async ({ page, api }) => {
  await clear(api);
  await send(api, { title: 'Klicktest eins', severity: 'warning' });
  try {
    await signIn(page);
    await page.goto('/#incidents');
    const button = page.locator('#active .item', { hasText: 'Klicktest eins' }).getByRole('button', { name: 'Als behoben markieren' });
    await button.focus();
    await send(api, { title: 'Klicktest zwei', severity: 'error' });
    await expect(page.locator('#active .item')).toHaveCount(2, { timeout: 10_000 });
    await expect(button).toBeFocused();
    await button.press('Enter');
    await expect(page.locator('#history .item', { hasText: 'Klicktest eins' })).toBeVisible();
    await expect(page.locator('#homeTitle')).toBeFocused();
    await expect(page.locator('#homeTitle')).toHaveText('Eine Störung läuft');
  } finally { await clear(api); }
});

test('a new server leads through three steps until all are done', async ({ page, request }) => {
  let computers = [], integrations = [], rules = [];
  await page.route('**/api/admin/computers', (r) => r.fulfill({ json: { now: 1790000000, computers, msi_version: null, entra_min_version: null, server_version: '0.13.0' } }));
  await page.route('**/api/admin/integrations', (r) => r.fulfill({ json: { integrations } }));
  await page.route('**/api/admin/rules', (r) => r.fulfill({ json: { rules, integrations: [] } }));
  await signIn(page);
  await page.goto('/#incidents');
  const steps = page.locator('#firstList li');
  await expect(steps).toHaveCount(3);
  await expect(steps.locator('a')).toHaveText(['Installieren', 'Quelle verbinden', 'Neue Regel']);
  await checkPage(page, request, 'first steps');
  computers = [{ computer: 'pc-1', user: 'a', version: '0.13.0', last_seen: 1790000000, signed_off_at: 0, entra: false }];
  await expect(steps.nth(0)).toContainText('Erledigt', { timeout: 10_000 });
  await expect(steps.nth(1)).not.toContainText('Erledigt');
  integrations = [{ id: 'x', name: 'Klicktest', unmatched: 'draft', delay_seconds: 0, targets: [], created_at: 1, last_seen: null, events: 0 }];
  rules = [{ id: 'r' }];
  await expect(page.locator('#firstSteps')).toBeHidden({ timeout: 10_000 });
  await page.unrouteAll({ behavior: 'ignoreErrors' });
});

// The line to write a message is always there, and the bar below it shows what the desks show.
test('the form unfolds in place, and the messages take turns in one bar', async ({ page, api, playwright, request }) => {
  await clear(api);
  const client = await playwright.request.newContext({ baseURL: process.env.UI_TEST_BASE, extraHTTPHeaders: { Authorization: 'Bearer ' + process.env.UI_TEST_CLIENT } });
  try {
    await signIn(page);
    await page.goto('/#incidents');
    const bar = page.locator('#preview'), turn = page.locator('#stageTurn'), title = page.locator('#iTitle');
    await expect(bar).toBeHidden();
    await expect(page.locator('#stageNote')).toHaveText('Gerade läuft nichts, auf den PCs ist keine Leiste zu sehen.');
    // A silent alarm stands in the list, not in the bar.
    expect((await client.get('/api/client/state?user=klicktest&computer=PC-KLICKTEST-08&version=0.13.0')).ok()).toBeTruthy();
    expect((await client.post('/api/client/alarm', { data: { user: 'klicktest', computer: 'PC-KLICKTEST-08' } })).ok()).toBeTruthy();
    await expect(page.locator('#alarms .item')).toHaveCount(1, { timeout: 10_000 });
    await expect(bar).toBeHidden();
    await send(api, { title: 'Klicktest A', severity: 'error' });
    await expect(bar).toHaveText('Störung: Klicktest A', { timeout: 10_000 });
    await expect(turn).toBeHidden(); // nothing to take turns with
    await send(api, { title: 'Klicktest B', severity: 'info' });
    await expect(turn).toHaveText(/^[12] von 2$/, { timeout: 10_000 });
    const first = await bar.textContent();
    await expect(bar).not.toHaveText(first, { timeout: 10_000 });
    await page.getByRole('button', { name: 'Anhalten' }).click();
    const held = await bar.textContent();
    await page.waitForTimeout(8000);
    await expect(bar).toHaveText(held);
    await page.getByRole('button', { name: 'Weiterlaufen lassen' }).click();
    await expect(bar).not.toHaveText(held, { timeout: 10_000 });
    await checkPage(page, request, 'messages taking turns');
    // One below the other, both over the full width.
    const running = await page.locator('#activeCard').boundingBox(), over = await page.locator('#history').boundingBox();
    expect(over.y).toBeGreaterThan(running.y + running.height);
    // Folded: only the title. Enter unfolds and sends nothing; what is running stays below.
    await expect(page.locator('#iSend')).toBeHidden();
    await title.focus();
    await expect(page.locator('#iSend')).toBeHidden();
    await page.keyboard.press('Enter');
    await expect(page.locator('#iSend')).toBeVisible();
    await expect(title).toBeFocused();
    await expect(page.locator('#active .item')).toHaveCount(2);
    await page.getByRole('button', { name: 'Abbrechen' }).click();
    await expect(page.locator('#iSend')).toBeHidden();
    // Typing unfolds as well and loses no letter; the bar now shows the draft and stays with it.
    await title.focus();
    await page.keyboard.type('Drucker');
    await expect(title).toHaveValue('Drucker');
    await expect(page.locator('#iSend')).toBeVisible();
    await expect(bar).toHaveText('Störung: Drucker');
    await expect(turn).toBeHidden();
    await page.locator('#iTiles button').first().click();
    await page.locator('#iSend').click();
    await expect(page.locator('#homeMsg')).toHaveText('Gesendet.');
    await expect(page.locator('#iSend')).toBeHidden();
    await expect(title).toHaveValue('');
    await expect(turn).toHaveText(/ von 3$/);
    // A change takes the whole page.
    await page.locator('#active .item', { hasText: 'Klicktest B' }).getByRole('button', { name: 'Ändern' }).click();
    await expect(page.locator('#homeLists')).toBeHidden();
    await expect(bar).toHaveText('Hinweis: Klicktest B');
    await page.goBack();
    await expect(page.locator('#homeLists')).toBeVisible();
    await expect(title).toBeHidden(); // the change begun is not mistaken for a new message
    await expect(turn).toHaveText(/ von 3$/);
  } finally { await client.dispose(); await clear(api); }
});
