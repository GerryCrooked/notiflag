// The click test of the rule lists, for the silent alarm and for monitoring (A2).
const fs = require('fs');
const path = require('path');
const { test, expect, signIn, checkPage } = require('./fixtures');

const FILES = path.join(__dirname, 'files');
const today = () => new Date().toISOString().slice(0, 10);

// One rule list on its page: the filter and the list; export, import and earlier states are in a box of
// their own above the page (io), opened with a button.
function rules(page, kind) {
  const tools = page.locator(kind === 'alarm' ? '#alarmRulesTools' : '#rulesTools');
  const list = page.locator(kind === 'alarm' ? '#alarmRules' : '#rules');
  const items = list.locator('.item');
  const io = page.locator(kind === 'alarm' ? '#alarmIo' : '#rulesIo');
  const openIo = async () => {
    const button = page.locator(kind === 'alarm' ? '#alarmIoOpen' : '#rulesIoOpen');
    if (await button.getAttribute('aria-expanded') === 'false') await button.click();
  };
  return {
    tools, list, items,
    // By its heading only: a warning in another entry may name the rule too.
    item: (text) => items.filter({ has: page.locator('.body strong', { hasText: text }) }),
    count: tools.locator('.rtools .hint').first(),
    msg: io.locator(':scope > .msg'),
    filter: async (text) => { await tools.locator('.rfilter').fill(text); },
    names: async () => (await items.locator(kind === 'alarm' ? 'strong' : 'code').allTextContents())
      .map((s) => s.replace(/^\d+\.\s*/, '').trim()),
    exportFile: async (testInfo) => {
      await openIo();
      const [download] = await Promise.all([page.waitForEvent('download'), io.getByRole('button', { name: 'Exportieren' }).click()]);
      const file = testInfo.outputPath(download.suggestedFilename());
      await download.saveAs(file);
      return file;
    },
    importBox: io.locator('.importbox'),
    choose: async (file) => { await io.locator('input[type=file]').setInputFiles(file); },
    apply: io.locator('.importbox').getByRole('button', { name: 'Übernehmen' }),
    undo: io.locator(':scope > .msg').getByRole('button', { name: 'Rückgängig' }),
    history: io.locator('.histbox'),
    openHistory: async () => { await openIo(); await io.getByRole('button', { name: 'Frühere Stände…' }).click(); },
  };
}

async function openPage(page, tab, sub) {
  await page.locator(`#nav [data-tab=${tab}]`).click();
  await page.locator(`#${tab}Nav [data-sub=${sub}]`).click();
}

async function addAlarmRule(page, { name, tags, source }) {
  await page.locator('#alarmRuleNew').click();
  await page.locator('#arName').fill(name);
  await page.locator('#arTags').fill(tags);
  const sources = page.locator('#arSources');
  await sources.locator('select').selectOption('host');
  await sources.locator('input[list]').fill(source);
  await sources.locator('input[list]').press('Enter');
  await page.locator('#arTargets [data-all]').click(); // everyone has to be chosen on purpose
  await page.locator('#arSave').click();
  await expect(rules(page, 'alarm').item(name)).toHaveCount(1);
}

async function addMonitoringRule(page, { pattern, title, tags }) {
  await page.locator('#ruleNew').click();
  await page.locator('#rPattern').fill(pattern);
  await page.locator('#rTitle').fill(title);
  await page.locator('#rTags').fill(tags);
  await page.locator('#rTargets [data-all]').click(); // everyone has to be chosen on purpose
  await page.locator('#rSave').click();
  await expect(rules(page, 'monitoring').item(title)).toHaveCount(1);
}

test('silent alarm rules: create, keywords, filter, order, edit, export, import, delete', async ({ page, api, request }, testInfo) => {
  await signIn(page);
  await openPage(page, 'rules', 'alarm');
  const r = rules(page, 'alarm');
  await expect(r.count).toHaveText('Regeln: 0 von höchstens 5000');
  await checkPage(page, request, 'empty alarm rules');

  await addAlarmRule(page, { name: 'Klicktest A', tags: 'KlickTest standort-nord', source: 'PC-A' });
  await addAlarmRule(page, { name: 'Klicktest B', tags: 'klicktest standort-sued kritis', source: 'PC-B' });
  await addAlarmRule(page, { name: 'Klicktest C', tags: 'klicktest standort-nord kritis', source: 'PC-C' });
  // Keywords are stored in small letters and shown as chips that name their keyword.
  await expect(r.item('Klicktest A').locator('.chip.tag')).toHaveText(['klicktest', 'standort-nord']);
  await expect(r.item('Klicktest A').getByRole('button', { name: 'Regeln mit dem Schlagwort klicktest zeigen' })).toBeVisible();
  await checkPage(page, request, 'three alarm rules');

  // An invalid keyword: a German message, nothing stored.
  await page.locator('#alarmRuleNew').click();
  await page.locator('#arName').fill('Klicktest X');
  await page.locator('#arTags').fill('ä!');
  await page.locator('#arSources select').selectOption('host');
  await page.locator('#arSources input[list]').fill('PC-X');
  await page.locator('#arTargets [data-all]').click();
  page.expectRefused();
  await page.locator('#arSave').click();
  await expect(page.locator('#arMsg')).toHaveText('Schlagwörter dürfen nur Kleinbuchstaben, Ziffern, - _ und Punkte enthalten (höchstens 40 Zeichen)');
  await expect(r.items).toHaveCount(3);
  await checkPage(page, request, 'invalid keyword');
  await page.locator('#arCancel').click();
  await expect(page.locator('#arName')).toHaveValue('Klicktest A');

  // Filter: keywords and words together, an empty filter shows all again.
  await r.filter('tag:kritis');
  await expect.poll(() => r.names()).toEqual(['Klicktest B', 'Klicktest C']);
  await expect(r.count).toHaveText('Angezeigte Regeln: 2 von 3');
  await r.filter('tag:kritis nord');
  await expect.poll(() => r.names()).toEqual(['Klicktest C']);
  await r.filter('');
  await expect(r.items).toHaveCount(3);

  // Order: C to the top; it stays there after a reload.
  await r.item('Klicktest C').locator('.choose').click();
  await r.item('Klicktest C').locator('button', { hasText: '↑' }).click();
  await expect.poll(() => r.names()).toEqual(['Klicktest A', 'Klicktest C', 'Klicktest B']);
  await r.item('Klicktest C').locator('button', { hasText: '↑' }).click();
  await expect.poll(() => r.names()).toEqual(['Klicktest C', 'Klicktest A', 'Klicktest B']);
  await page.reload();
  await expect(r.items).toHaveCount(3);
  await expect.poll(() => r.names()).toEqual(['Klicktest C', 'Klicktest A', 'Klicktest B']);

  // Edit, with the kind of the first source shown; cancel leaves the rule as it was.
  await r.item('Klicktest B').locator('.choose').click();
  await expect(page.locator('#arHeading')).toHaveText('Regel ändern');
  await expect(page.locator('#arName')).toHaveValue('Klicktest B');
  await expect(page.locator('#arSources select')).toHaveValue('computer');
  await page.locator('#arName').fill('Anders');
  await page.locator('#arCancel').click();
  await expect(page.locator('#arName')).toHaveValue('Klicktest B');
  await page.locator('#arName').fill('Klicktest B2');
  await page.locator('#arSave').click();
  await expect(r.item('Klicktest B2')).toHaveCount(1);
  await expect.poll(() => r.names()).toEqual(['Klicktest C', 'Klicktest A', 'Klicktest B2']);
  await checkPage(page, request, 'after editing');

  // Export.
  const file = await r.exportFile(testInfo);
  expect(path.basename(file)).toBe(`notiflag-alarm-rules-${today()}.json`);
  const exported = JSON.parse(fs.readFileSync(file, 'utf8'));
  expect(exported.format).toBe('notiflag-alarm-rules');
  expect(exported.rules.map((x) => x.name)).toEqual(['Klicktest C', 'Klicktest A', 'Klicktest B2']);

  // Delete all shown, with the number in the question.
  await r.filter('tag:klicktest');
  await r.tools.getByRole('button', { name: 'Alle angezeigten löschen' }).click();
  await expect(r.items).toHaveCount(0);
  expect(page.dialogs.at(-1)).toBe('3 Regeln löschen? Rückgängig machen kannst du das danach unter „Frühere Stände“.');
  await expect(r.msg).toHaveText('3 Regeln gelöscht. Rückgängig');
  await r.filter('');

  // Import the same file (sync is the default): same rules, same order, plus the import keyword.
  await r.choose(file);
  await expect(r.importBox).toContainText('Keine Probleme gefunden');
  await expect(r.importBox.locator('select')).toHaveValue('sync');
  await expect(r.importBox.locator('input:not([type=checkbox])')).toHaveValue(`import-${today()}`);
  await expect(r.importBox).toContainText('3 neu, 0 geändert, 0 unverändert, 0 entfallen');
  await checkPage(page, request, 'import preview');
  await r.apply.click();
  await expect(r.msg).toHaveText('3 neu, 0 geändert, 0 entfallen. Regeln insgesamt: 3. Rückgängig');
  await expect.poll(() => r.names()).toEqual(['Klicktest C', 'Klicktest A', 'Klicktest B2']);
  await expect(r.item('Klicktest A').locator('.chip.tag')).toHaveText(['klicktest', 'standort-nord', `import-${today()}`]);

  // The same file again changes nothing.
  await r.choose(file);
  await expect(r.importBox).toContainText('0 neu, 0 geändert, 3 unverändert, 0 entfallen');
  await r.apply.click();
  await expect(r.msg).toHaveText('0 neu, 0 geändert, 0 entfallen. Regeln insgesamt: 3.');
  await expect.poll(() => r.names()).toEqual(['Klicktest C', 'Klicktest A', 'Klicktest B2']);

  // An edited file: one rule changed (it keeps its place), one new (at the end, with the keyword),
  // one missing (it stays unless asked, and the preview names it).
  const edited = JSON.parse(fs.readFileSync(file, 'utf8'));
  edited.rules = edited.rules.filter((x) => x.name !== 'Klicktest C');
  edited.rules.find((x) => x.name === 'Klicktest A').title = 'Hilfe am Empfang';
  edited.rules.push({ ...edited.rules[0], id: '', name: 'Klicktest D', tags: [] });
  const editedFile = testInfo.outputPath('bearbeitet.json');
  fs.writeFileSync(editedFile, JSON.stringify(edited));
  await r.choose(editedFile);
  await expect(r.importBox).toContainText('1 neu, 1 geändert, 1 unverändert, 0 entfallen');
  await r.importBox.getByText('Was sich ändert').click();
  await expect(r.importBox.locator('details.changes').first()).toContainText('(Klicktest A)title: – → Hilfe am Empfang');
  await expect(r.importBox.locator('details.changes').nth(1)).toContainText('Nicht in der Datei: 1');
  await r.importBox.getByLabel('Auch Regeln löschen, die nicht in der Datei stehen').check();
  await expect(r.importBox).toContainText('1 neu, 1 geändert, 1 unverändert, 1 entfallen');
  await r.importBox.getByLabel('Auch Regeln löschen, die nicht in der Datei stehen').uncheck();
  await checkPage(page, request, 'sync preview');
  await r.apply.click();
  await expect(r.msg).toHaveText('1 neu, 1 geändert, 0 entfallen. Regeln insgesamt: 4. Rückgängig');
  await expect.poll(() => r.names()).toEqual(['Klicktest C', 'Klicktest A', 'Klicktest B2', 'Klicktest D']);
  await expect(r.item('Klicktest D').locator('.chip.tag')).toHaveText([`import-${today()}`]);

  // A broken file: exactly rules 1 and 2 are named, nothing can be applied, the list stays.
  await r.choose(path.join(FILES, 'kaputt.json'));
  await expect(r.importBox.locator('.problems li')).toHaveCount(2);
  await expect(r.importBox.locator('.problems li').nth(0)).toContainText('Regel 1 (Kaputt 1)');
  await expect(r.importBox.locator('.problems li').nth(1)).toContainText('Regel 2 (Kaputt 2)');
  await expect(r.importBox).toContainText('2 Probleme:');
  await expect(r.apply).toBeDisabled();
  await checkPage(page, request, 'broken file');
  await r.importBox.getByRole('button', { name: 'Abbrechen' }).click();
  await expect.poll(() => r.names()).toEqual(['Klicktest C', 'Klicktest A', 'Klicktest B2', 'Klicktest D']);

  // A file of the other kind is refused.
  await r.choose(path.join(FILES, 'monitoring.json'));
  await expect(r.importBox).toContainText('Das sind Monitoring-Regeln. Hier werden Regeln für den stillen Alarm erwartet.');
  await expect(r.apply).toBeDisabled();
  await r.importBox.getByRole('button', { name: 'Abbrechen' }).click();

  // Replacing everything asks with the number of rules that go.
  await r.choose(file);
  await r.importBox.locator('select').selectOption('replace');
  await expect(r.apply).toBeEnabled();
  await r.apply.click();
  await expect(r.msg).toHaveText('3 Regeln importiert. Regeln insgesamt: 3. Rückgängig');
  expect(page.dialogs.at(-1)).toBe('Alle Regeln ersetzen? 4 vorhandene Regeln werden gelöscht.');

  // Undo (A5): "Replace all", then "Undo" gives exactly the old list, keywords included; and the
  // undo itself can be undone.
  const replaced = (await (await api.get('/api/admin/alarm/rules')).json()).rules;
  await r.undo.click();
  await expect(r.msg).toHaveText('Früherer Stand wiederhergestellt: 4 Regeln. Rückgängig');
  await expect.poll(() => r.names()).toEqual(['Klicktest C', 'Klicktest A', 'Klicktest B2', 'Klicktest D']);
  await expect(r.item('Klicktest D').locator('.chip.tag')).toHaveText([`import-${today()}`]);
  await r.undo.click();
  await expect.poll(async () => (await (await api.get('/api/admin/alarm/rules')).json()).rules).toEqual(replaced);

  // A single rule: the confirm question, then it is gone, and comes back from the earlier states.
  await r.item('Klicktest A').locator('.choose').click();
  await page.locator('#arDelete').click();
  await expect(r.items).toHaveCount(2);
  await expect(r.msg).toHaveText('Regel gelöscht. Rückgängig');
  await r.openHistory();
  const states = r.history.locator('.snapshots li');
  await expect(states.first()).toContainText('vor dem Löschen einer Regel · 3 Regeln ·');
  await expect(states.nth(1)).toContainText('vor einer Wiederherstellung · 4 Regeln');
  await checkPage(page, request, 'earlier states');
  await states.first().getByRole('button', { name: 'Wiederherstellen' }).click();
  expect(page.dialogs.at(-1)).toBe('Diesen Stand mit 3 Regeln wiederherstellen? Die jetzige Liste wird vorher gesichert.');
  await expect.poll(() => r.names()).toEqual(['Klicktest C', 'Klicktest A', 'Klicktest B2']);
  await expect(states.first()).toContainText('vor einer Wiederherstellung · 2 Regeln');
  await r.history.getByRole('button', { name: 'Schließen' }).click();
  await expect(r.history).toBeHidden();
  await checkPage(page, request, 'end of alarm rules');
  expect((await (await api.get('/api/admin/alarm/rules')).json()).rules.map((x) => x.name)).toEqual(['Klicktest C', 'Klicktest A', 'Klicktest B2']);
});

test('undo: a state that names a deleted group says so and changes nothing', async ({ page, api, request }) => {
  const team = await (await api.post('/api/admin/teams', { data: { name: 'Nachtschicht', targets: ['host:PC-NACHT-*'] } })).json();
  await api.post('/api/admin/alarm/rules', { data: { name: 'Nacht', enabled: true, sources: ['team:Nachtschicht'] } });
  await api.post('/api/admin/alarm/rules', { data: { name: 'Tag', enabled: true, sources: ['host:PC-*'] } });
  await signIn(page);
  await openPage(page, 'rules', 'alarm');
  const r = rules(page, 'alarm');
  await r.item('Nacht').locator('.choose').click();
  await page.locator('#arDelete').click();
  await expect(r.items).toHaveCount(1);
  expect((await api.delete('/api/admin/teams/' + team.id)).ok()).toBe(true);
  await r.undo.click();
  await expect(r.msg).toContainText('Dieser Stand nennt eine Benachrichtigungsgruppe, die es nicht mehr gibt: Nachtschicht.');
  await expect(r.msg).toContainText('Geändert wurde nichts.');
  await expect(r.msg.locator('.problems li')).toHaveText(['Regel 1 (Nacht): Unbekannte Benachrichtigungsgruppe']);
  await checkPage(page, request, 'restore refused');
  await expect.poll(() => r.names()).toEqual(['Tag']);
});

test('monitoring rules: create, edit, cancel, order, filter, export, import, wrong kind, delete', async ({ page, api, request }, testInfo) => {
  await signIn(page);
  await openPage(page, 'rules', 'monitoring');
  const r = rules(page, 'monitoring');
  await checkPage(page, request, 'empty monitoring rules');

  await addMonitoringRule(page, { pattern: 'klicktest-mail*/*', title: 'E-Mail ist gestört', tags: 'klicktest mail' });
  await addMonitoringRule(page, { pattern: '*klicktest-vpn*', title: 'VPN fällt aus', tags: 'Klicktest VPN' });
  // A new rule comes last.
  await expect.poll(() => r.names()).toEqual(['klicktest-mail*/*', '*klicktest-vpn*']);
  await expect(r.item('VPN fällt aus').locator('.chip.tag')).toHaveText(['klicktest', 'vpn']);
  await checkPage(page, request, 'two monitoring rules');

  // Edit and cancel.
  await r.item('E-Mail ist gestört').locator('.choose').click();
  await r.item('VPN fällt aus').locator('.choose').click();
  await expect(page.locator('#ruleHeading')).toHaveText('Regel ändern');
  await expect(page.locator('#rPattern')).toHaveValue('*klicktest-vpn*');
  await expect(page.locator('#rCancel')).toBeHidden();
  await page.locator('#rPattern').fill('anders');
  await page.locator('#rCancel').click();
  await expect(page.locator('#rPattern')).toHaveValue('*klicktest-vpn*');
  await page.locator('#rTitle').fill('VPN ist gestört');
  await page.locator('#rSave').click();
  await expect(r.item('VPN ist gestört')).toHaveCount(1);

  // Order and reload.
  await r.item('VPN ist gestört').locator('button', { hasText: '↑' }).click();
  await expect.poll(() => r.names()).toEqual(['*klicktest-vpn*', 'klicktest-mail*/*']);
  await page.reload();
  await expect(r.items).toHaveCount(2);
  await expect.poll(() => r.names()).toEqual(['*klicktest-vpn*', 'klicktest-mail*/*']);

  // Filter.
  await r.filter('tag:vpn');
  await expect.poll(() => r.names()).toEqual(['*klicktest-vpn*']);
  await r.filter('');

  // Export, delete all shown, import the same file.
  const file = await r.exportFile(testInfo);
  expect(path.basename(file)).toBe(`notiflag-monitoring-rules-${today()}.json`);
  expect(JSON.parse(fs.readFileSync(file, 'utf8')).format).toBe('notiflag-monitoring-rules');
  await r.filter('tag:klicktest');
  await r.tools.getByRole('button', { name: 'Alle angezeigten löschen' }).click();
  await expect(r.items).toHaveCount(0);
  expect(page.dialogs.at(-1)).toBe('2 Regeln löschen? Rückgängig machen kannst du das danach unter „Frühere Stände“.');
  await r.filter('');
  await r.choose(file);
  await expect(r.importBox).toContainText('Keine Probleme gefunden');
  await r.apply.click();
  await expect(r.msg).toHaveText('2 neu, 0 geändert, 0 entfallen. Regeln insgesamt: 2. Rückgängig');
  await expect.poll(() => r.names()).toEqual(['*klicktest-vpn*', 'klicktest-mail*/*']);

  // A prepared monitoring file (not tried by hand in the click test).
  await r.choose(path.join(FILES, 'monitoring.json'));
  await expect(r.importBox).toContainText('Keine Probleme gefunden');
  await r.apply.click();
  await expect(r.msg).toHaveText('2 neu, 0 geändert, 0 entfallen. Regeln insgesamt: 4. Rückgängig');
  await expect(r.item('E-Mail ist gestört').first().locator('.chip.tag')).toContainText(['mail']);
  await checkPage(page, request, 'monitoring import');

  // The list changes between preview and apply: nothing is stored, the preview is made again.
  await r.choose(file);
  await expect(r.importBox).toContainText('0 neu, 0 geändert, 2 unverändert, 0 entfallen');
  expect((await api.post('/api/admin/rules', { data: { pattern: 'klicktest-dazwischen*', title: 'Dazwischen' } })).ok()).toBeTruthy();
  page.expectRefused();
  await r.apply.click();
  await expect(r.msg).toHaveText('Die Regeln haben sich seit der Vorschau geändert. Die Vorschau wurde neu erstellt: Sieh sie dir noch einmal an.');
  await expect(r.importBox).toContainText('Nicht in der Datei: 3');
  // The list shows the change from in between at once (click test rc.2, B2), and after a reload too.
  await expect.poll(() => r.names()).toEqual(['*klicktest-vpn*', 'klicktest-mail*/*', 'mail*/*', '*vpn*', 'klicktest-dazwischen*']);
  await r.importBox.getByRole('button', { name: 'Abbrechen' }).click();
  await page.reload();
  await expect.poll(() => r.names()).toEqual(['*klicktest-vpn*', 'klicktest-mail*/*', 'mail*/*', '*vpn*', 'klicktest-dazwischen*']);

  // An alarm file is refused here.
  await r.choose(path.join(FILES, 'kaputt.json'));
  await expect(r.importBox).toContainText('Das sind Regeln für den stillen Alarm. Hier werden Monitoring-Regeln erwartet.');
  await expect(r.apply).toBeDisabled();
  await r.importBox.getByRole('button', { name: 'Abbrechen' }).click();

  // One rule deleted on its own.
  await r.item('VPN fällt aus').locator('.choose').click();
  await page.locator('#rDelete').click();
  await expect(r.items).toHaveCount(4);
  await checkPage(page, request, 'end of monitoring rules');
});

test('the address switches tabs at once, with Back and Forward', async ({ page }) => {
  await signIn(page);
  await page.evaluate(() => { location.hash = '#rules/monitoring'; });
  await expect(page.locator('#rulesNav [data-sub=monitoring]')).toHaveClass(/on/);
  await page.locator('#rulesNav [data-sub=alarm]').click();
  await expect(page).toHaveURL(/#rules\/alarm$/);
  await page.goBack();
  await expect(page.locator('#rulesNav [data-sub=monitoring]')).toHaveClass(/on/);
  await page.goForward();
  await expect(page.locator('#rulesNav [data-sub=alarm]')).toHaveClass(/on/);
  await page.evaluate(() => { location.hash = '#incidents'; });
  await expect(page.locator('#tab-incidents')).toBeVisible();
});

test('rules that never apply: warning at the rule, jump, after saving, in the import preview', async ({ page, api, request }, testInfo) => {
  for (const rule of [
    { name: 'Empfang', enabled: true, sources: ['host:PC-EMPFANG-*'] },
    { name: 'Empfang 1', enabled: true, sources: ['host:PC-EMPFANG-01'] },
  ]) expect((await api.post('/api/admin/alarm/rules', { data: rule })).ok()).toBeTruthy();
  await signIn(page);
  await openPage(page, 'rules', 'alarm');
  const r = rules(page, 'alarm');
  const note = r.item('Empfang 1').locator('.never');
  await expect(note).toHaveText('Greift nie: Regel 1 „Empfang“ kommt vorher. Regel 1 zeigen');
  await expect(r.items.first().locator('.never')).toHaveCount(0);
  await checkPage(page, request, 'never applies');
  await note.getByRole('button', { name: 'Regel 1 zeigen' }).click();
  await expect(r.items.first()).toHaveClass(/flash/);

  // Saving such a rule works, and says so.
  await page.locator('#alarmRuleNew').click();
  await page.locator('#arName').fill('Empfang 2');
  const sources = page.locator('#arSources');
  await sources.locator('select').selectOption('host');
  await sources.locator('input[list]').fill('PC-EMPFANG-02');
  await sources.locator('input[list]').press('Enter');
  await page.locator('#arTargets [data-all]').click();
  await page.locator('#arSave').click();
  await expect(page.locator('#arMsg')).toHaveText('Gespeichert. Greift nie: Regel 1 „Empfang“ kommt vorher.');
  await expect(r.items.locator('.never')).toHaveCount(2);
  // Switched off, the first rule hides nothing.
  await r.items.first().locator('.choose').click();
  await page.locator('#arEnabled').uncheck();
  await page.locator('#arSave').click();
  await expect(r.items.locator('.never')).toHaveCount(0);

  // Monitoring: the import preview names the rules that would never apply, and still allows Apply.
  await openPage(page, 'rules', 'monitoring');
  const m = rules(page, 'monitoring');
  const file = testInfo.outputPath('greift-nie.json');
  fs.writeFileSync(file, JSON.stringify([{ pattern: '*', title: 'Alles' }, { pattern: 'mail*', title: 'Mail' }]));
  await m.choose(file);
  await expect(m.importBox.locator('.never-list summary')).toHaveText('1 Regel würde nie greifen');
  await m.importBox.locator('.never-list summary').click();
  await expect(m.importBox.locator('.never-list li')).toHaveText(['Regel 2 (mail*): Greift nie: Regel 1 „*“ kommt vorher.']);
  await checkPage(page, request, 'never applies in the import preview');
  await expect(m.apply).toBeEnabled();
});

// Findings of the click test of 0.11.0-rc.2.
test('click test rc.2: undo ends with the next change, stale preview reloads the list, messages in view', async ({ page, api, request }) => {
  for (const name of ['Klicktest A', 'Klicktest B', 'Klicktest C'])
    expect((await api.post('/api/admin/alarm/rules', { data: { name, enabled: name !== 'Klicktest C', sources: ['host:PC-' + name.slice(-1)] } })).ok()).toBeTruthy();
  await signIn(page);
  await openPage(page, 'rules', 'alarm');
  const r = rules(page, 'alarm');

  // The question names the rule; Undo is gone once another rule is added (B1).
  await r.item('Klicktest B').locator('.choose').click();
  await page.locator('#arDelete').click();
  expect(page.dialogs.at(-1)).toBe('Regel 2 „Klicktest B“ löschen?');
  await expect(r.undo).toBeVisible();
  await addAlarmRule(page, { name: 'Klicktest D', tags: '', source: 'PC-D' });
  await expect(r.undo).toHaveCount(0);
  // An Undo of another tab, after the list changed, is refused and changes nothing.
  const d = await (await api.delete('/api/admin/alarm/rules/' + (await r.item('Klicktest D').getAttribute('data-rule')))).json();
  await api.post('/api/admin/alarm/rules', { data: { name: 'Klicktest E', enabled: true, sources: ['host:PC-E'] } });
  const refused = await api.post(`/api/admin/alarm/rules/snapshots/${d.snapshot}/restore`, { data: { base: d.base } });
  expect(refused.status()).toBe(409);

  // A stale preview reloads the list as well (B2).
  await page.reload();
  const file = path.join(test.info().outputPath('c.json'));
  fs.writeFileSync(file, JSON.stringify([{ name: 'Klicktest C', enabled: false, sources: ['host:PC-C'] }]));
  await r.choose(file);
  await expect(r.importBox).toContainText('0 neu, 0 geändert, 1 unverändert');
  const c = (await (await api.get('/api/admin/alarm/rules')).json()).rules.find((x) => x.name === 'Klicktest C');
  await api.put('/api/admin/alarm/rules/' + c.id, { data: { ...c, enabled: true } });
  page.expectRefused();
  await r.apply.click();
  await expect(r.msg).toHaveText('Die Regeln haben sich seit der Vorschau geändert. Die Vorschau wurde neu erstellt: Sieh sie dir noch einmal an.');
  await expect(r.item('Klicktest C').locator('.chip', { hasText: 'aus' })).toHaveCount(0);
  await expect(r.importBox).toContainText('1 geändert');
  await r.importBox.getByRole('button', { name: 'Abbrechen' }).click();
  // Nachtest N2: the note about the preview goes with it.
  await expect(r.msg).toHaveText('');

  // The answer of a restore stands right above the earlier states, not below them (B3).
  await r.openHistory();
  await r.history.locator('.snapshots li').first().getByRole('button', { name: 'Wiederherstellen' }).click();
  await expect(r.msg).toContainText('Früherer Stand wiederhergestellt');
  const msgBox = await r.msg.boundingBox(), historyBox = await r.history.boundingBox();
  expect(msgBox.y).toBeLessThan(historyBox.y);
  await checkPage(page, request, 'click test rc.2');
});

test('click test rc.2: a change of language closes the open import', async ({ page, api, request }) => {
  await api.post('/api/admin/alarm/rules', { data: { name: 'Klicktest A', enabled: true, sources: ['host:PC-A'] } });
  await signIn(page);
  await openPage(page, 'rules', 'alarm');
  const r = rules(page, 'alarm');
  await r.choose(path.join(FILES, 'kaputt.json'));
  await expect(r.importBox).toBeVisible();
  // The language changes (as from the settings): the import built in German closes (B5).
  const settings = await (await api.get('/api/admin/settings')).json();
  await api.put('/api/admin/settings', { data: { ...settings, language: 'en' } });
  try {
    await page.reload();
    await openPage(page, 'rules', 'alarm');
    await expect(rules(page, 'alarm').importBox).toBeHidden();
  } finally {
    await api.put('/api/admin/settings', { data: { ...settings, language: 'de' } });
  }

});

// Nachtest N1: a message of the group form stayed in the old language after a change of language.
test('a change of language takes away the messages written in the old one', async ({ page }) => {
  await signIn(page);
  await openPage(page, 'deploy', 'groups');
  await page.locator('#teamNew').click();
  await page.locator('#tName').fill('Nachtest-Gruppe');
  // Without members the server refuses: any message will do here.
  page.expectRefused();
  await page.locator('#teamSave').click();
  await expect(page.locator('#teamMsg')).not.toHaveText('');
  await openPage(page, 'settings', 'general');
  await page.locator('#sLanguage').selectOption('en');
  try {
    await page.locator('#settingsForm button[data-msg="brandingMsg"]').click();
    await expect(page.locator('#brandingMsg')).toHaveText('Saved.');
    await openPage(page, 'deploy', 'groups');
    await expect(page.locator('#teamMsg')).toHaveText('');
  } finally {
    await openPage(page, 'settings', 'general');
    await page.locator('#sLanguage').selectOption('de');
    await page.locator('#settingsForm button[data-msg="brandingMsg"]').click();
    await expect(page.locator('#brandingMsg')).toHaveText('Gespeichert.');
  }
});
