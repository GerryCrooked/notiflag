// The page of the rules for the silent alarm: "for everyone else" as the last row of the list, how the alarm
// runs, recipients chosen on purpose, the test alarm that names the people it goes to.
const { test, expect, signIn, checkPage } = require('./fixtures');

const answer = (page, yes) => { page.removeAllListeners('dialog'); page.on('dialog', async (d) => { page.dialogs.push(d.message()); await (yes ? d.accept() : d.dismiss()); }); };
const UNSAVED = 'Deine Änderungen sind noch nicht gespeichert und gehen verloren. Trotzdem fortfahren?';
const FIELDS = ['alarm_targets', 'alarm_fallback', 'alarm_fallback_targets', 'alarm_escalation', 'alarm_title', 'alarm_message', 'alarm_minutes', 'alarm_enabled'];

const settingsOf = async (api) => (await api.get('/api/admin/settings')).json();
const put = async (api, data) => { const r = await api.put('/api/admin/settings', { data }); expect(r.ok(), await r.text()).toBeTruthy(); };
const listed = async (api) => (await (await api.get('/api/admin/alarm/rules')).json()).rules;
const add = async (api, name, more = {}) => {
  const r = await api.post('/api/admin/alarm/rules', { data: { name: 'Klicktest ' + name, enabled: true, sources: ['host:PC-' + name], ...more } });
  expect(r.ok(), await r.text()).toBeTruthy();
  return r.json();
};
const row = (page, name) => page.locator('#alarmRules .item:not(.folder)').filter({ has: page.locator('strong').getByText('Klicktest ' + name) });
// The lines of "how this alarm runs": [when, what].
const course = (page) => page.locator('#arCourse li').evaluateAll((all) => all.map((li) => [...li.children].map((x) => x.textContent)));
const CLAIMED = [['Übernommen', 'Alle Empfänger sehen, wer sich kümmert; nach 2 Minuten ist die Entwarnung möglich'], ['+ 5 Min.', 'Ohne Entwarnung geht der Alarm an alle Computer']];
async function open(page) {
  await signIn(page);
  await page.goto('/#rules/alarm');
  await page.reload();
  await expect(page.locator('#arCourse li').first()).toBeVisible();
}

let before;
test.beforeEach(async ({ api }) => {
  before = Object.fromEntries(Object.entries(await settingsOf(api)).filter(([k]) => FIELDS.includes(k)));
  await put(api, { alarm_targets: ['team:EDV'], alarm_fallback: 'all', alarm_fallback_targets: [], alarm_escalation: [], alarm_title: '', alarm_message: '', alarm_minutes: 0 });
});
test.afterEach(async ({ api }) => { await put(api, before); });

test('for everyone else: the last row, opened and saved like a rule, with its own fields only', async ({ page, api, request }) => {
  await open(page);
  // Without a rule it is what the page shows.
  await expect(page.locator('#arHeading')).toHaveText('Für alle anderen');
  await expect(page.locator('#alarmRest')).toHaveAttribute('aria-pressed', 'true');
  await expect(page.locator('#arDelete')).toBeHidden();
  await expect(page.locator('#arSave')).toHaveText('Alles gespeichert');
  await checkPage(page, request, 'for everyone else, no rules');

  await add(api, 'A');
  await page.reload();
  await expect(page.locator('#arName')).toHaveValue('Klicktest A');
  await expect(page.locator('#alarmStandardForm')).toBeHidden();
  await page.locator('#alarmRest').focus();
  await page.keyboard.press('Enter');
  await expect(page.locator('#alarmStandardForm')).toBeVisible();
  await expect(page.locator('#alarmRuleForm')).toBeHidden();
  await expect(row(page, 'A').locator('.choose')).toHaveAttribute('aria-pressed', 'false');

  await put(api, { subtitle: 'Von nebenan', alarm_minutes: 7 }); // another admin, meanwhile
  await page.locator('#sAlarmTexts summary').click();
  await page.locator('#sAlarmTitle').fill('Klicktest Hilfe');
  await page.locator('#sAlarmMessage').fill('Klicktest kommen');
  await expect(page.locator('#arSave')).toHaveText('Speichern');
  // Going to a rule asks; No keeps the entries.
  answer(page, false);
  await row(page, 'A').locator('.choose').click();
  expect(page.dialogs).toEqual([UNSAVED]);
  await expect(page.locator('#sAlarmTitle')).toHaveValue('Klicktest Hilfe');
  await page.locator('#arSave').click();
  await expect(page.locator('#arMsg')).toHaveText('Gespeichert.');
  expect(await settingsOf(api)).toMatchObject({ alarm_title: 'Klicktest Hilfe', alarm_message: 'Klicktest kommen', alarm_targets: ['team:EDV'], subtitle: 'Von nebenan', alarm_minutes: 7 });
  await expect(page.locator('#sAlarmTitle')).toBeVisible();
  // Saved: the rule opens without a question.
  await row(page, 'A').locator('.choose').click();
  await expect(page.locator('#arName')).toHaveValue('Klicktest A');
  expect(page.dialogs.length).toBe(1);
  // Yes drops the entries for good: nothing is left to ask about.
  await page.locator('#alarmRest').click();
  await page.locator('#sAlarmTitle').fill('Verworfen');
  answer(page, true);
  await row(page, 'A').locator('.choose').click();
  expect(page.dialogs.length).toBe(2);
  await page.locator('#nav [data-tab=incidents]').click();
  await expect(page.locator('#tab-incidents')).toBeVisible();
  expect(page.dialogs.length).toBe(2);
  await put(api, { subtitle: '' });
});

test('how this alarm runs, in words, from what is entered', async ({ page, api, request }) => {
  await put(api, { alarm_escalation: [{ minutes: 3, all: false, targets: ['team:Empfang'] }] });
  await add(api, 'A', { targets: ['team:EDV'], fallback: 'targets', fallback_targets: ['team:Empfang'],
    escalation: [{ minutes: 2, all: false, targets: ['team:Empfang'] }, { minutes: 9, all: false, targets: ['host:PC-CHEF'] }] });
  await open(page);
  const EDV = 'Benachrichtigungsgruppe: EDV', EMPFANG = 'Benachrichtigungsgruppe: Empfang';
  const secret = page.locator('#arSecret');
  await expect.poll(() => course(page)).toEqual([['Sofort', EDV], ['Niemand online', 'Zusätzlich an ' + EMPFANG],
    ['Nach 2 Min.', `Zusätzlich an ${EMPFANG}, falls sich noch niemand kümmert`], ['Nach 9 Min.', 'Zusätzlich an Computer: PC-CHEF, falls sich noch niemand kümmert'], ...CLAIMED]);
  await expect(secret).toHaveText('Bleibt bei den gewählten Empfängern, außer wenn 5 Minuten nach der Übernahme die Entwarnung fehlt.');
  await checkPage(page, request, 'how a rule runs');

  // A step to everyone, entered first in time: the later one changes nothing any more, and it is not confidential.
  await page.locator('#arStepAdd').click();
  const step = page.locator('#arSteps .step').nth(2);
  await expect.poll(async () => (await course(page)).at(-3)).toEqual(['Nach 14 Min.', 'Noch niemand gewählt']);
  await step.locator('input[type=number]').fill('4');
  await step.locator('select').first().selectOption('all');
  await expect.poll(async () => (await course(page)).slice(3, 5)).toEqual([['Nach 4 Min.', 'Zusätzlich an alle Computer, falls sich noch niemand kümmert'],
    ['Nach 9 Min.', 'Ändert nichts, der Alarm geht schon an alle']]);
  await expect(secret).toHaveText('Nicht vertraulich: Dieser Alarm kann schon ohne Übernahme an alle Computer gehen.');
  await step.getByRole('button', { name: 'Stufe entfernen' }).click();
  await expect(page.locator('#arStepAdd')).toBeFocused();

  // As for everyone else: the values saved there, and no fallback beyond a note.
  await page.locator('#arEscalation').selectOption('');
  await page.locator('#arFallback').selectOption('off');
  await expect.poll(() => course(page)).toEqual([['Sofort', EDV], ['Niemand online', 'Nur ein Hinweis unter „Meldungen“'],
    ['Nach 3 Min.', `Zusätzlich an ${EMPFANG}, falls sich noch niemand kümmert`], ...CLAIMED]);
  // To everyone at once: no fallback is needed.
  await page.locator('#arTargets [data-all]').click();
  await expect.poll(() => course(page)).toEqual([['Sofort', 'Alle'], ['Nach 3 Min.', 'Ändert nichts, der Alarm geht schon an alle'], ...CLAIMED]);

  // An alarm that ends by itself never comes to later steps.
  await page.locator('#arCancel').click();
  await put(api, { alarm_minutes: 5 });
  await page.reload();
  await expect.poll(async () => (await course(page)).slice(3)).toEqual([['Nach 9 Min.', 'Entfällt, der Alarm endet vorher'], ...CLAIMED, ['Nach 5 Min.', 'Der Alarm endet von selbst']]);
});

test('recipients are chosen on purpose, own values, and a wrong number out of sight holds up nothing', async ({ page, api, request }) => {
  await add(api, 'alt'); // from before, without recipients: it goes to everyone
  await open(page);
  await expect(page.locator('#arTargets .chip')).toHaveText(['Alle×']);
  await page.locator('#alarmRuleNew').click();
  await expect(page.locator('#arName')).toBeFocused();
  await page.locator('#arName').fill('Klicktest neu');
  await page.locator('#arSources select').selectOption('host');
  await page.locator('#arSources input[list]').fill('PC-NEU-*');
  await page.locator('#arSave').click();
  await expect(page.locator('#arMsg')).toHaveText('Wähle zuerst einen Empfänger.');
  expect((await listed(api)).length).toBe(1);
  await page.locator('#arTargets select').selectOption('team');
  await page.locator('#arTargets').getByRole('checkbox', { name: 'EDV' }).check();
  // Fallback recipients: nobody is chosen yet, and the server says so.
  await page.locator('#arFallback').selectOption('targets');
  await expect(page.locator('#arFallbackTargets .chip')).toHaveText(['Noch niemand gewählt']);
  page.expectRefused();
  await page.locator('#arSave').click();
  await expect(page.locator('#arMsg')).toHaveText('Wähle die Ersatzempfänger');
  await page.locator('#arFallbackTargets select').selectOption('team');
  await page.locator('#arFallbackTargets').getByRole('checkbox', { name: 'Empfang' }).check();
  // A step with an impossible number, then back to the steps for everyone else.
  await page.locator('#arEscalation').selectOption('own');
  await page.locator('#arStepAdd').click();
  await page.locator('#arSteps input[type=number]').fill('0');
  await page.locator('#arEscalation').selectOption('');
  await checkPage(page, request, 'new alarm rule');
  await page.locator('#arSave').click();
  await expect(page.locator('#arMsg')).toHaveText('Gespeichert.');
  expect((await listed(api))[1]).toMatchObject({ name: 'Klicktest neu', enabled: true, sources: ['host:PC-NEU-*'], targets: ['team:EDV'],
    fallback: 'targets', fallback_targets: ['team:Empfang'], escalation: null, title: null });
  // What is chosen is seen at once; choosing more is folded away.
  await expect(page.locator('#arFallbackTargets .chip')).toHaveText(['Benachrichtigungsgruppe: Empfang×']);
  await expect(page.locator('#arFallbackTargets select')).toBeHidden();
  await page.locator('#arFallbackTargets').getByText('Empfänger wählen').click();
  await expect(page.locator('#arFallbackTargets').getByRole('checkbox', { name: 'Empfang' })).toBeChecked();
});

test('a test alarm asks first and names the people it goes to', async ({ page, api, playwright }) => {
  const client = await playwright.request.newContext({ baseURL: process.env.UI_TEST_BASE, extraHTTPHeaders: { Authorization: 'Bearer ' + process.env.UI_TEST_CLIENT } });
  // The server only takes alarms from computers it has seen: the client checks in first.
  for (const pc of ['PC-PROBE-01', 'PC-ANDERS']) expect((await client.get(`/api/client/state?computer=${pc}&version=0.13.3`)).ok()).toBeTruthy();
  // It stores them every few seconds, not at once.
  await expect.poll(async () => (await (await api.get('/api/admin/computers')).json()).computers.map((c) => c.computer.toUpperCase()), { timeout: 20000 })
    .toEqual(expect.arrayContaining(['PC-PROBE-01', 'PC-ANDERS']));
  await add(api, 'PROBE', { sources: ['host:PC-PROBE-01'], targets: ['team:Empfang'], escalation: [{ minutes: 2, all: true, targets: [] }] });
  const open_ = async () => (await (await api.get('/api/admin/incidents')).json()).incidents.filter((i) => i.status === 'active' && i.severity === 'alarm');
  try {
    await open(page);
    await page.locator('#arProbe').click();
    await expect(page.locator('#arWhichMsg')).toHaveText('Computer eingeben.');
    answer(page, false);
    await page.locator('#arComputer').fill('pc-probe-01');
    await page.locator('#arProbe').click();
    await expect.poll(() => page.dialogs).toEqual(['Probealarm von PC-PROBE-01 jetzt auslösen? Er geht an echte Leute:\n\nRegel „Klicktest PROBE“\nEmpfänger: Benachrichtigungsgruppe: Empfang\n'
      + 'Eskalation: 2 min: an alle Computer\nNiemand online: An alle Computer']);
    expect(await open_()).toEqual([]);
    // The check alone asks and sends nothing.
    await page.locator('#arCheck').click();
    await expect(page.locator('#arWhich')).toContainText('Regel „Klicktest PROBE“');
    expect(page.dialogs.length).toBe(1);
    // In the settings the same question.
    await page.goto('/#settings/alarm');
    await page.locator('#sTestComputer').fill('PC-ANDERS');
    await page.locator('#sTestRaise').click();
    await expect.poll(() => page.dialogs.length).toBe(2);
    expect(page.dialogs[1]).toContain('Keine Regel passt, es gilt „Für alle anderen“\nEmpfänger: Benachrichtigungsgruppe: EDV\n');
    answer(page, true);
    await page.goto('/#rules/alarm');
    await page.locator('#arProbe').click();
    await expect(page.locator('#arWhichMsg')).toHaveText('Probealarm ausgelöst – siehe Meldungen.');
    expect((await open_()).length).toBe(1);
  } finally {
    for (const i of await open_()) await api.post(`/api/admin/incidents/${i.id}/resolve`);
    await client.dispose();
  }
});

test('two admins, the note when the alarm is off, and half a window', async ({ page, api, request }) => {
  const a = await add(api, 'A', { targets: ['team:EDV'] });
  await add(api, 'B', { targets: ['team:EDV'] });
  await open(page);
  await expect(page.locator('#alarmRulesOff')).toBeHidden();
  await page.locator('#arName').fill('Klicktest von mir');
  expect((await api.delete('/api/admin/alarm/rules/' + a.id)).ok()).toBeTruthy();
  page.expectRefused();
  await page.locator('#arSave').click();
  await expect(page.locator('#arMsg')).toHaveText(/^Diese Regel wurde inzwischen gelöscht/);
  await page.locator('#arSave').click();
  await expect(page.locator('#arMsg')).toHaveText('Gespeichert.');
  expect((await listed(api)).map((r) => r.name)).toEqual(['Klicktest B', 'Klicktest von mir']);

  await put(api, { alarm_enabled: false });
  await page.setViewportSize({ width: 960, height: 768 });
  await page.reload();
  await expect(page.locator('#alarmRulesOff')).toBeInViewport();
  await expect(page.locator('#alarmRules')).toBeVisible();
  await expect(page.locator('#alarmRest')).toBeVisible();
  await expect(page.locator('#alarmDesk .ruleedit')).toBeHidden();
  await page.locator('#alarmRest').click();
  await expect(page.locator('#alarmRules')).toBeHidden();
  await expect(page.locator('#sAlarmFallback')).toBeVisible();
  await expect(page.locator('#arSave')).toBeInViewport();
  expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);
  await checkPage(page, request, 'for everyone else in half a window');
  await page.locator('#alarmToList').click();
  await expect(page.locator('#alarmRest')).toBeFocused();
});

test('with an add-on: its recipients, and never as somebody who raises an alarm', async ({ page, api }) => {
  await page.route('**/api/meta', async (route) => {
    const r = await route.fetch();
    await route.fulfill({ response: r, json: { ...(await r.json()), script: true } });
  });
  await page.route('**/ext.js', (route) => route.fulfill({ contentType: 'text/javascript', body: `
    Notiflag.extend({ kinds: [{ kind: 'customer', label: 'Kunde', options: () => ['nord'], labelFor: (v) => 'Kunde ' + v }] });` }));
  await open(page);
  await page.locator('#alarmRuleNew').click();
  await expect(page.locator('#arSources option[value=customer]')).toHaveCount(0);
  await page.locator('#arTargets select').selectOption('customer');
  await page.locator('#arTargets input[list]').fill('nord');
  await expect.poll(async () => (await course(page))[0]).toEqual(['Sofort', 'Kunde nord']);
  await page.locator('#arCancel').click();
  await page.unrouteAll({ behavior: 'ignoreErrors' });
});
