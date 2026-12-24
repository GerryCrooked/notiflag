// Name and source of a monitoring rule (0.14): in the form, the list and its filter, what happens when the
// source is deleted, and files that name it.
const { test, expect, signIn, checkPage } = require('./fixtures');

const answer = (page, yes) => { page.removeAllListeners('dialog'); page.on('dialog', async (d) => { page.dialogs.push(d.message()); await (yes ? d.accept() : d.dismiss()); }); };
const add = async (api, name) => (await (await api.post('/api/admin/integrations', { data: { name: 'Klicktest ' + name, unmatched: 'ignore' } })).json());
const rules = async (api) => (await (await api.get('/api/admin/rules')).json()).rules;
const rule = async (api, data) => {
  const r = await api.post('/api/admin/rules', { data: { title: 'Titel ' + data.pattern, targets: ['team:EDV'], ...data } });
  expect(r.ok(), await r.text()).toBeTruthy();
  return r.json();
};
const row = (page, text) => page.locator('#rules .item:not(.folder)', { hasText: text });
const clear = async (api) => {
  await api.put('/api/admin/rules', { data: { rules: [] } });
  await api.delete('/api/admin/inbound');
  for (const g of (await (await api.get('/api/admin/integrations')).json()).integrations) await api.delete('/api/admin/integrations/' + g.id);
};
test.beforeEach(({ api }) => clear(api));
test.afterEach(({ api }) => clear(api));

test('a rule gets a name and a source, and applies to that source only', async ({ page, api, request }) => {
  const a = await add(api, 'Zabbix'), b = await add(api, 'PRTG');
  await signIn(page);
  await page.goto('/#rules/monitoring');
  await page.locator('#ruleNew').click();
  await page.locator('#rName').fill('Klicktest Mailserver');
  await page.locator('#rSource').selectOption({ label: 'Klicktest Zabbix' });
  await page.locator('#rPattern').fill('klicktest-mail*/*');
  await page.locator('#rTitle').fill('E-Mail ist gestört');
  await page.locator('#ruleForm [data-all]').click();
  await page.locator('#rSave').click();
  await expect(page.locator('#ruleMsg')).toContainText('Gespeichert.');
  await expect(row(page, 'Klicktest Mailserver')).toContainText('Klicktest Zabbix');
  expect((await rules(api))[0]).toMatchObject({ name: 'Klicktest Mailserver', source: a.integration.id });
  await checkPage(page, request, 'a rule with a name and a source');

  // The trial of the page asks with the source, as a real alert does.
  const check = async (source) => { await page.locator('#mcIntegration').selectOption({ label: source }); await page.locator('#mcCheck').click(); };
  await page.locator('#mcHost').fill('klicktest-mail1'); await page.locator('#mcService').fill('SMTP');
  await check('Klicktest Zabbix');
  await expect(page.locator('#mcResult')).toContainText('Regel 1 „Klicktest Mailserver“ greift');
  await check('Klicktest PRTG');
  await expect(page.locator('#mcResult')).toContainText('Keine Regel greift');
  const hook = async (x) => (await (await request.post('/api/hooks/' + x.token, { data: { status: 'DOWN', host: 'klicktest-mail1', service: 'SMTP' } })).json()).events;
  expect(await hook(b)).toEqual(['ignored']);
  expect(await hook(a)).toEqual(['created']);
  for (const i of (await (await api.get('/api/admin/incidents')).json()).incidents) if (i.status === 'active') await api.post(`/api/admin/incidents/${i.id}/resolve`);

  // How many of the latest alerts it would have fitted counts those of its source.
  await expect(page.locator('#rTrial')).not.toBeEmpty();
  await page.locator('#rSource').selectOption({ label: 'Alle Quellen' });
  await expect(page.locator('#rTrial')).toContainText('2 der letzten 2');
  await page.locator('#rSource').selectOption({ label: 'Klicktest PRTG' });
  await expect(page.locator('#rTrial')).toContainText('1 von 1');
  // Without a name the list shows the title.
  await page.locator('#rName').fill('');
  await page.locator('#rSave').click();
  await expect(row(page, 'E-Mail ist gestört')).toContainText('Klicktest PRTG');

  // A rule made from an alert is for the source the alert came from.
  await page.goto('/#monitoring');
  await page.locator('#ibList .entry', { hasText: 'Klicktest Zabbix' }).locator('.toggle').click();
  await page.locator('#ibList .detail').getByRole('button', { name: 'Regel daraus machen' }).click();
  await expect(page.locator('#rSource')).toHaveValue(a.integration.id);
});

test('the filter by source, and rules hidden behind others', async ({ page, api, request }) => {
  const a = (await add(api, 'Zabbix')).integration, b = (await add(api, 'PRTG')).integration;
  await rule(api, { pattern: 'klicktest-*', source: a.id });
  await rule(api, { pattern: 'klicktest-mail*', source: b.id });
  await rule(api, { pattern: 'klicktest-vpn*' });
  const last = await rule(api, { pattern: 'klicktest-db*', source: a.id });
  // Only the last one is behind another: the first takes every alert of the same source, not those of others.
  expect(last.never.map((x) => x.id)).toEqual([last.id]);
  await signIn(page);
  await page.goto('/#rules/monitoring');
  const codes = () => page.locator('#rules .item:not(.folder) code').allTextContents();
  await expect.poll(codes).toHaveLength(4);
  await page.locator('#rulesSource').selectOption({ label: 'Klicktest PRTG' });
  await expect.poll(codes).toEqual(['klicktest-mail*', 'klicktest-vpn*']);
  await expect(page.locator('#rulesTools')).toContainText('Angezeigte Regeln: 2 von 4');
  await checkPage(page, request, 'rules filtered by source');
  await page.locator('#rulesSource').selectOption({ label: 'Alle Quellen' });
  await expect.poll(codes).toHaveLength(4);
  await page.setViewportSize({ width: 960, height: 800 });
  expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);
});

test('a deleted source: its rules stay, are marked and fit nothing', async ({ page, api, request }) => {
  const a = await add(api, 'Zabbix'), b = await add(api, 'PRTG');
  await rule(api, { pattern: 'klicktest-*', name: 'Klicktest nur Zabbix', source: a.integration.id });
  await signIn(page);
  await page.goto('/#monitoring');
  const card = page.locator('#integrations .source', { hasText: 'Klicktest Zabbix' });
  await expect(card.locator('.rulecount')).toHaveText('Regeln: 1 nur für diese Quelle, 0 für alle Quellen');
  await card.getByRole('button', { name: 'Verbindung' }).click();
  answer(page, true);
  await page.locator('#gDelete').click();
  await expect(page.locator('#sourcesMsg')).toContainText('gelöscht');
  expect(page.dialogs.at(-1)).toContain('1 Regel gilt nur für diese Quelle. Sie bleibt, greift aber nicht mehr.');
  expect((await rules(api))[0].source).toBe(a.integration.id);
  const hook = await request.post('/api/hooks/' + b.token, { data: { status: 'DOWN', host: 'klicktest-1', service: 'x' } });
  expect((await hook.json()).events, 'it does not become a rule for all').toEqual(['ignored']);

  await page.goto('/#rules/monitoring');
  await expect(row(page, 'Klicktest nur Zabbix').locator('.never')).toHaveText('Quelle fehlt: Klicktest Zabbix. Die Regel greift nicht.');
  await expect(page.locator('#rSource option:checked')).toHaveText('Quelle fehlt: Klicktest Zabbix');
  await checkPage(page, request, 'a rule whose source is missing');
  await page.locator('#rulesSource').selectOption({ label: 'Klicktest PRTG' });
  await expect(row(page, 'Klicktest nur Zabbix')).toHaveCount(0);
  await page.locator('#rulesSource').selectOption({ label: 'Quelle fehlt' });
  await expect(row(page, 'Klicktest nur Zabbix')).toHaveCount(1);
  // Changing something else keeps it that way; another source makes it apply again.
  await row(page, 'Klicktest nur Zabbix').locator('.choose').click();
  await page.locator('#rTitle').fill('Anderer Titel');
  await page.locator('#rSave').click();
  await expect(page.locator('#ruleMsg')).toContainText('Gespeichert.');
  expect((await rules(api))[0]).toMatchObject({ title: 'Anderer Titel', source: a.integration.id });
  await page.locator('#rSource').selectOption({ label: 'Klicktest PRTG' });
  await page.locator('#rSave').click();
  await expect(row(page, 'Klicktest nur Zabbix').locator('.never')).toHaveCount(0);
  expect((await rules(api))[0].source).toBe(b.integration.id);
});

test('files name the source; an unknown one is a problem of its rule', async ({ page, api, request }) => {
  const a = (await add(api, 'Zabbix')).integration;
  await rule(api, { pattern: 'klicktest-*', source: a.id });
  const file = await (await api.get('/api/admin/rules/export')).json();
  expect(file.version).toBe(2);
  expect(file.rules[0].source).toBe('Klicktest Zabbix');
  file.rules[0].source = 'klicktest zabbix'; // case does not matter
  file.rules.push({ pattern: 'klicktest-*', title: 'Für alle' }, { pattern: 'klicktest-x', title: 'x', source: 'Klicktest Nagios' });
  await signIn(page);
  await page.goto('/#rules/monitoring');
  await page.locator('#rulesIoOpen').click();
  const pick = async () => page.locator('#rulesIo input[type=file]').setInputFiles({ name: 'r.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(file)) });
  await pick();
  await page.locator('#rulesIo select').selectOption('sync');
  await expect(page.locator('#rulesIo .problems li')).toHaveText(['Regel 3 (klicktest-x): Eine Quelle mit diesem Namen gibt es nicht: Klicktest Nagios']);
  await checkPage(page, request, 'import with an unknown source');
  // Same pattern, for all sources: a rule of its own beside the one for Zabbix.
  file.rules.pop();
  await pick();
  await page.locator('#rulesIo select').selectOption('sync');
  await expect(page.locator('#rulesIo')).toContainText('1 neu, 0 geändert, 1 unverändert');
});
