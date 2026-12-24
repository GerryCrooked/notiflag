// Approving an alert that waits: with other words and recipients, and on request with a rule for the next time (0.14).
const { test, expect, signIn, checkPage } = require('./fixtures');

const answer = (page, yes) => { page.removeAllListeners('dialog'); page.on('dialog', async (d) => { page.dialogs.push(d.message()); await (yes ? d.accept() : d.dismiss()); }); };
const incidents = async (api) => (await (await api.get('/api/admin/incidents')).json()).incidents;
const rules = async (api) => (await (await api.get('/api/admin/rules')).json()).rules;
const clear = async (api) => {
  await api.put('/api/admin/rules', { data: { rules: [] } });
  await api.delete('/api/admin/inbound');
  for (const g of (await (await api.get('/api/admin/integrations')).json()).integrations) await api.delete('/api/admin/integrations/' + g.id);
  for (const i of await incidents(api)) await api.delete('/api/admin/incidents/' + i.id);
};
let hook;
test.beforeEach(async ({ api, request }) => {
  await clear(api);
  const made = await (await api.post('/api/admin/integrations', { data: { name: 'Klicktest Zabbix', unmatched: 'draft', delay_seconds: 0, targets: ['team:EDV'] } })).json();
  hook = async (host, service, status = 'DOWN') => (await (await request.post('/api/hooks/' + made.token, { data: { status, host, service, message: 'Zeitlimit' } })).json()).events[0];
  hook.source = made.integration.id;
});
test.afterEach(({ api }) => clear(api));
async function open(page, host = 'klicktest-sw2') {
  await hook(host, 'Ping');
  await signIn(page);
  await page.goto('/#incidents');
  await page.locator('#drafts .item', { hasText: host }).locator('[data-act=adapt]').click();
  await expect(page.locator('#iHeading')).toHaveText('Alarm freigeben');
}

test('an alert goes out with other words, and a rule does it the next time', async ({ page, api, request }) => {
  await open(page);
  await expect(page.locator('#iHint')).toContainText('Klicktest Zabbix, klicktest-sw2 / Ping');
  await expect(page.locator('#iTitle')).toBeFocused();
  await expect(page.locator('#iTargets')).toContainText('EDV');
  await expect(page.locator('#iPattern')).toHaveText('klicktest-sw2/Ping');
  await page.locator('#iScope').selectOption({ label: 'alle Dienste dieses Hosts' });
  await expect(page.locator('#iPattern')).toHaveText('klicktest-sw2/*');
  await page.locator('#iTitle').fill('Netzwerk im Lager gestört');
  await expect(page.locator('#iSend')).toContainText('Regel anlegen');
  await checkPage(page, request, 'approving an alert');
  await page.locator('#iSend').click();
  await expect(page.locator('#homeMsg')).toHaveText('Gesendet. Die Regel für das nächste Mal ist angelegt.');
  expect((await incidents(api))[0]).toMatchObject({ status: 'active', title: 'Netzwerk im Lager gestört', message: 'Zeitlimit', targets: ['team:EDV'] });
  expect(await rules(api)).toMatchObject([{ pattern: 'klicktest-sw2/*', title: 'Netzwerk im Lager gestört', message: '{message}', targets: ['team:EDV'], source: hook.source }]);
  expect(await hook('klicktest-sw2', 'SNMP')).toBe('created');
  expect(await hook('klicktest-sw2', 'Ping', 'UP')).toBe('resolved');
});

test('only this time: no rule, and everyone is asked for', async ({ page, api }) => {
  await open(page);
  await page.locator('#iTiles [data-target="host:local"], #iTiles button').first().click();
  answer(page, false);
  await page.locator('#iOnce').click();
  expect(page.dialogs.pop()).toContain('an alle Computer senden?');
  expect((await incidents(api))[0].status).toBe('draft');
  answer(page, true);
  await page.locator('#iOnce').click();
  await expect(page.locator('#homeMsg')).toHaveText('Gesendet.');
  expect((await incidents(api))[0]).toMatchObject({ status: 'active', targets: [] });
  expect(await rules(api)).toEqual([]);
});

test('a template fills in the words and leaves the recipients', async ({ page }) => {
  await open(page);
  await page.locator('#iTpls button').first().click();
  await expect(page.locator('#iHeading')).toHaveText('Alarm freigeben');
  await expect(page.locator('#iTitle')).not.toHaveValue(/klicktest/);
  await expect(page.locator('#iTargets')).toContainText('EDV');
  answer(page, true);
  await page.locator('#iCancel').click();
  await expect(page.locator('#drafts')).toContainText('klicktest-sw2');
});

test('a rule that takes the alert already is named instead of a second one', async ({ page, api }) => {
  await hook('klicktest-sw2', 'Ping');
  await api.post('/api/admin/rules', { data: { pattern: 'klicktest-*', title: 'Switch gestört', targets: ['team:EDV'] } });
  await signIn(page);
  await page.goto('/#incidents');
  await page.locator('#drafts [data-act=adapt]').click();
  await expect(page.locator('#iCovered')).toContainText('Regel 1 „klicktest-*“ deckt diesen Alarm schon ab.');
  await expect(page.locator('#iRuleBox')).toBeHidden();
  await expect(page.locator('#iOnce')).toBeHidden();
  await page.locator('#iSend').click();
  await expect(page.locator('#homeMsg')).toHaveText('Gesendet.');
  expect(await rules(api)).toHaveLength(1);
});

test('the all-clear or another admin comes first: said, and nothing is sent', async ({ page, api }) => {
  await open(page);
  await page.locator('#iTitle').fill('Lager gestört');
  await hook('klicktest-sw2', 'Ping', 'UP');
  await expect(page.locator('#iConflict')).toHaveText('Dieser Alarm ist inzwischen vorbei oder wurde verworfen. Es wurde nichts gesendet.', { timeout: 10000 });
  await expect(page.locator('#iSend')).toHaveAttribute('aria-disabled', 'true');
  await expect(page.locator('#iTitle')).toHaveValue('Lager gestört');
  answer(page, true);
  await page.locator('#iCancel').click();
  expect(await rules(api)).toEqual([]);

  await hook('klicktest-sw3', 'Ping');
  await page.reload();
  await page.locator('#drafts [data-act=adapt]').click();
  await expect(page.locator('#iHeading')).toHaveText('Alarm freigeben');
  const [i] = (await incidents(api)).filter((x) => x.status === 'draft');
  const before = await (await api.get('/api/admin/incidents')).json();
  await page.route('**/api/admin/incidents', (r) => r.fulfill({ json: before }));
  await api.post(`/api/admin/incidents/${i.id}/publish`);
  page.expectRefused(); // the page has not heard of it yet
  await page.locator('#iSend').click();
  await expect(page.locator('#incidentMsg')).toContainText('Ein anderer Admin hat diese Meldung schon freigegeben');
  await page.unroute('**/api/admin/incidents');
  await expect(page.locator('#iConflict')).toContainText('hat diesen Alarm inzwischen freigegeben', { timeout: 10000 });
  expect(await rules(api)).toEqual([]);
});
