// Sources as a file, a new address for one of them, and the inbound log as a table (0.14).
const fs = require('fs');
const { test, expect, signIn, checkPage } = require('./fixtures');

const answer = (page, yes) => { page.removeAllListeners('dialog'); page.on('dialog', async (d) => { page.dialogs.push(d.message()); await (yes ? d.accept() : d.dismiss()); }); };
const listed = async (api) => (await (await api.get('/api/admin/integrations')).json()).integrations;
const add = async (api, name, more = {}) => (await api.post('/api/admin/integrations', { data: { name: 'Klicktest ' + name, unmatched: 'ignore', delay_seconds: 0, ...more } })).json();
const clear = async (api) => {
  for (const g of await listed(api)) await api.delete('/api/admin/integrations/' + g.id);
  await api.delete('/api/admin/inbound');
};
test.beforeEach(({ api }) => clear(api));
test.afterEach(({ api }) => clear(api));
async function open(page) {
  await signIn(page);
  await page.goto('/#monitoring');
  await page.reload();
  await expect(page.locator('#ibState')).toHaveText('Läuft');
}
const saved = async (page, click) => { const [d] = await Promise.all([page.waitForEvent('download'), click()]); return { name: d.suggestedFilename(), text: fs.readFileSync(await d.path(), 'utf8') }; };
const status = async (request, address, host = 'klicktest-x') => (await request.post(address, { data: { status: 'DOWN', host, service: 'Ping' } })).status();

test('sources go into a file without their address and come back with new ones', async ({ page, api, request, context }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  const a = await add(api, 'Zabbix', { delay_seconds: 30, targets: ['team:EDV'] });
  await add(api, 'PRTG');
  await open(page);
  await page.locator('#srcIoOpen').click();
  await checkPage(page, request, 'import and export');
  const file = await saved(page, () => page.locator('#srcExport').click());
  expect(file.name).toMatch(/^notiflag-sources-\d{4}-\d\d-\d\d\.json$/);
  expect(file.text).not.toMatch(/sb_|token|hash/i);
  const data = JSON.parse(file.text);
  expect(data.sources).toHaveLength(2);

  // PRTG is gone, Zabbix is there with another waiting time.
  await api.delete('/api/admin/integrations/' + (await listed(api)).find((g) => g.name.endsWith('PRTG')).id);
  await api.put('/api/admin/integrations/' + a.integration.id, { data: { delay_seconds: 5 } });
  data.sources.push({ name: 'Klicktest Veeam', unmatched: 'publish', delay_seconds: 0, targets: [] });
  const pick = (x) => page.locator('#srcFile').setInputFiles({ name: 'quellen.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(x)) });
  await pick(data);
  await expect(page.locator('#srcPreview')).toContainText('2 neu, 0 geändert, 0 unverändert, 1 übersprungen');
  await expect(page.locator('#srcPreview')).toContainText('Klicktest Veeam: Unverändert veröffentlichen · 0 s · Alle');
  await page.locator('#srcExisting').selectOption('update');
  await expect(page.locator('#srcPreview')).toContainText('5 s → 30 s');
  await checkPage(page, request, 'the preview of an import');
  expect(await listed(api)).toHaveLength(1);
  await page.locator('#srcApply').click();
  await expect(page.locator('#srcIoMsg')).toHaveText('Importiert: 2 neu, 1 geändert.');
  const rows = page.locator('#srcAddresses li');
  await expect(rows).toHaveCount(2);
  await checkPage(page, request, 'the new addresses');
  for (const text of await rows.locator('code').allTextContents()) expect(await status(request, text)).toBe(200);
  expect(await status(request, '/api/hooks/' + a.token)).toBe(200);
  // Closing asks until all of them are copied.
  answer(page, false);
  await rows.first().getByRole('button').click();
  await page.locator('#srcAddresses').getByRole('button', { name: 'Schließen' }).click();
  expect(page.dialogs.pop()).toContain('nicht kopiert');
  await page.locator('#srcAddresses').getByRole('button', { name: 'Alle kopieren' }).click();
  expect(await page.evaluate(() => navigator.clipboard.readText())).toMatch(/^Klicktest \w+\thttp.*\nKlicktest \w+\thttp/);
  await page.locator('#srcAddresses').getByRole('button', { name: 'Schließen' }).click();
  await expect(page.locator('#srcAddresses')).toBeHidden();

  // An unknown group is a problem, never everyone.
  await pick({ ...data, sources: [{ name: 'Klicktest Neu', targets: ['team:Klicktest weg'] }] });
  await expect(page.locator('#srcPreview')).toContainText('Klicktest Neu: Unbekannte Benachrichtigungsgruppe: team:Klicktest weg');
  await expect(page.locator('#srcApply')).toBeDisabled();
});

test('a new address ends the old one', async ({ page, api, request }) => {
  const a = await add(api, 'Zabbix');
  expect(await status(request, '/api/hooks/' + a.token)).toBe(200);
  await open(page);
  await page.locator('#integrations [data-act=open]').click();
  answer(page, false);
  await page.locator('#gRenew').click();
  expect(page.dialogs.pop()).toContain('Die alte gilt sofort nicht mehr');
  expect(await status(request, '/api/hooks/' + a.token)).toBe(200);
  answer(page, true);
  await page.locator('#gRenew').click();
  await expect(page.locator('#tokenBox')).toBeVisible();
  await expect(page.locator('#gRenew')).toBeHidden();
  await expect(page.locator('#gArrival')).toHaveText('An der neuen Adresse ist noch nichts angekommen.');
  await checkPage(page, request, 'a new address');
  expect(await status(request, '/api/hooks/' + a.token)).toBe(401);
  expect(await status(request, await page.locator('#tokenUrl').textContent())).toBe(200);
  await expect(page.locator('#gArrival')).toHaveText('Verbunden: Der erste Eingang ist da.', { timeout: 10000 });
});

test('Microsoft 365 has no address to replace', async ({ page, api }) => {
  await add(api, 'M365');
  await page.route('**/api/admin/m365', (r) => r.fulfill({ json: { configured: true, integration: 'klicktest m365', last_ok: null, last_error: null, open: [] } }));
  await open(page);
  await page.locator('#integrations [data-act=open]').click();
  await expect(page.locator('#gAddressHint')).toContainText('braucht keine Adresse');
  await expect(page.locator('#gRenew')).toBeHidden();
});

test('the log as CSV: what the filters show, and nothing runs as a formula', async ({ page, api, request }) => {
  const a = await add(api, 'Zabbix'), b = await add(api, 'PRTG');
  for (const host of ['=HYPERLINK("x")', '+49', '-1', '@SUM', 'klicktest "mail"; ä']) await status(request, '/api/hooks/' + a.token, host);
  await status(request, '/api/hooks/' + b.token, 'klicktest-prtg');
  await open(page);
  await page.locator('#ibIntegration').selectOption({ label: 'Klicktest Zabbix' });
  await expect(page.locator('#ibList .entry')).toHaveCount(5);
  await page.locator('#srcIoOpen').click();
  const file = await saved(page, () => page.locator('#ibCsv').click());
  expect(file.name).toMatch(/^notiflag-inbound-log-.*\.csv$/);
  expect(file.text.charCodeAt(0)).toBe(0xfeff);
  const lines = file.text.slice(1).trim().split('\r\n');
  expect(lines).toHaveLength(6);
  expect(lines[0]).toBe('"Zeit";"Zuerst";"Anzahl";"Quelle";"Host";"Dienst";"Titel";"Dringlichkeit";"Was Notiflag getan hat";"Regel"');
  const text = lines.join('\n');
  for (const x of ['"\'=HYPERLINK(""x"")"', '"\'+49"', '"\'-1"', '"\'@SUM"', '"klicktest ""mail""; ä"']) expect(text).toContain(x);
  expect(text).not.toMatch(/(^|;)"?[=+\-@]/m);
  expect(text).not.toContain('klicktest-prtg');
  await expect(page.locator('#srcIoMsg')).toHaveText('5 Einträge exportiert.');
});
