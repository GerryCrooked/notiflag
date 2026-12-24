// The frame of the web UI: menu and sub-pages with their addresses, what the menu shows (waiting
// approvals, open silent alarm, who is signed in), the running drill on every page, changes not saved
// yet, a server that is gone, add-ons, and colours that stay readable.
const { test, expect, signIn, checkPage } = require('./fixtures');

const PAGES = ['incidents', 'incidents/new', 'monitoring', 'rules/monitoring', 'rules/alarm', 'deploy/overview', 'deploy/groups', 'deploy/install',
  'settings/look', 'settings/bar', 'settings/offline', 'settings/alarm', 'settings/links', 'settings/backup'];
const nav = (page, tab) => page.locator(`#nav [data-tab="${tab}"]`);
const sub = (page, tab, name) => page.locator(`#${tab}Nav [data-sub="${name}"]`);
const settingsOf = async (api) => (await api.get('/api/admin/settings')).json();
const put = async (api, data) => expect((await api.put('/api/admin/settings', { data })).ok()).toBeTruthy();
const clear = async (api) => { for (const i of (await (await api.get('/api/admin/incidents')).json()).incidents) await api.delete('/api/admin/incidents/' + i.id); };
// Answers the next question of the page with no.
const sayNo = (page) => { page.removeAllListeners('dialog'); page.on('dialog', async (d) => { page.dialogs.push(d.message()); await d.dismiss(); }); };
const sayYes = (page) => { page.removeAllListeners('dialog'); page.on('dialog', async (d) => { page.dialogs.push(d.message()); await d.accept(); }); };
const UNSAVED = 'Deine Änderungen sind noch nicht gespeichert und gehen verloren. Trotzdem fortfahren?';

test('the menu, every page with its address, and Back', async ({ page, request }) => {
  await signIn(page);
  await expect(page.locator('#nav button')).toHaveText(['Meldungen', 'Monitoring', 'Regeln', 'Computer', 'Einstellungen']);
  await nav(page, 'rules').click();
  await expect(page).toHaveURL(/#rules\/monitoring$/);
  await expect(page.locator('#ruleForm')).toBeVisible();
  await expect(page.locator('#integrationForm')).toBeHidden();
  await sub(page, 'rules', 'alarm').click();
  await expect(page).toHaveURL(/#rules\/alarm$/);
  for (const id of ['#alarmRest', '#alarmDesk .ruleedit']) await expect(page.locator(id)).toBeVisible();
  await nav(page, 'monitoring').click();
  await expect(page).toHaveURL(/#monitoring$/);
  for (const id of ['#integrations', '#sourceNew', '#inbound']) await expect(page.locator(id)).toBeVisible();
  await nav(page, 'deploy').click();
  await expect(page).toHaveURL(/#deploy\/overview$/);
  await expect(page.locator('#cStates')).toBeVisible();
  await expect(page.locator('#dInstall')).toBeHidden();
  await sub(page, 'deploy', 'install').click();
  await expect(page.locator('#dInstall')).toContainText('msiexec');
  await expect(page.locator('#cStates')).toBeHidden();
  // The menu opens the sub-page seen last; the chosen entry is marked for screen readers too.
  await nav(page, 'rules').click();
  await expect(page).toHaveURL(/#rules\/alarm$/);
  await expect(page.locator('#nav [aria-current="page"]')).toHaveText('Regeln');
  await expect(sub(page, 'rules', 'alarm')).toHaveAttribute('aria-selected', 'true');
  await page.goBack();
  await expect(page).toHaveURL(/#deploy\/install$/);
  await expect(page.locator('#dInstall')).toBeVisible();
  await page.goForward();
  await expect(page.locator('#alarmStandardForm')).toBeVisible();
  for (const at of PAGES) {
    await page.goto('/#' + at);
    await expect(page.locator('#tab-' + at.split('/')[0])).toBeVisible();
    await page.waitForLoadState('networkidle');
    // The Windows sounds are listed by their English names.
    await checkPage(page, request, at, { english: at !== 'settings/bar' });
  }
});

test('old addresses lead to the new pages', async ({ page }) => {
  await signIn(page);
  for (const [old, now, shown] of [
    ['incidents', 'incidents', '#homeTitle'], ['incidents/new', 'incidents/new', '#incidentForm'], ['deploy', 'deploy/overview', '#computers'], ['monitoring', 'monitoring', '#sourceNew'],
    ['settings/monitoring', 'monitoring', '#inbound'], ['settings/groups', 'deploy/groups', '#teamForm'],
    ['settings/alarm', 'settings/alarm', '#sAlarmHotkey'], ['settings/general', 'settings/look', '#sName'], ['settings/bar', 'settings/bar', '#sPosition'],
    ['settings/sounds', 'settings/bar', '#sSounds'], ['settings/backup', 'settings/backup', '#bkDownload'], ['nowhere/at-all', 'incidents', '#homeTitle'],
  ]) {
    await page.goto('/#' + old);
    await page.reload(); // as a bookmark
    await expect(page.locator(shown), old).toBeVisible();
    await expect(page, old).toHaveURL(new RegExp('#' + now + '$'));
  }
});

test('waiting approvals and an open silent alarm on the menu, on every page', async ({ page, api, playwright }) => {
  await clear(api);
  const held = await (await api.post('/api/admin/integrations', { data: { name: 'Klicktest Freigabe', unmatched: 'draft', delay_seconds: 0 } })).json();
  const count = page.locator('#draftCount');
  try {
    await signIn(page);
    await page.goto('/#deploy/groups');
    await expect(count).toBeHidden();
    for (const host of ['klicktest-a', 'klicktest-b']) await api.post('/api/hooks/' + held.token, { data: { status: 'DOWN', host, title: host } });
    await expect(count.locator('[aria-hidden]')).toHaveText('2', { timeout: 15_000 });
    await expect(count.locator('.sr')).toHaveText('Wartende Freigaben: 2');
    const button = nav(page, 'incidents');
    await expect(button).not.toHaveClass(/alarm/);
    // A silent alarm on top: its own sign, not one number for both.
    const client = await playwright.request.newContext({ baseURL: process.env.UI_TEST_BASE, extraHTTPHeaders: { Authorization: 'Bearer ' + process.env.UI_TEST_CLIENT } });
    await client.get('/api/client/state?user=rahmen&computer=PC-RAHMEN-01&version=0.13.3');
    expect((await client.post('/api/client/alarm', { data: { user: 'rahmen', computer: 'PC-RAHMEN-01' } })).ok()).toBeTruthy();
    await client.dispose();
    await page.reload();
    await expect(button).toHaveClass(/alarm/);
    await expect(button).toHaveAttribute('data-alarms', '1');
    await expect(button).toHaveAttribute('title', 'Stille Alarme, um die sich noch niemand kümmert: 1, Wartende Freigaben: 2');
    expect(await button.evaluate((el) => getComputedStyle(el, '::after').content)).toContain('\u26a0');
    await expect(count.locator('[aria-hidden]')).toHaveText('2');
    await page.locator('#side').screenshot({ path: test.info().outputPath('menu.png') });
    await clear(api);
    await page.reload();
    await expect(page.locator('#who')).not.toBeEmpty();
    await expect(count).toBeHidden();
    await expect(button).not.toHaveClass(/alarm/);
  } finally {
    await clear(api);
    await api.delete('/api/admin/integrations/' + held.integration.id);
  }
});

test('a running drill is shown on every page and ends there', async ({ page, api, request }) => {
  const banner = page.locator('#testBanner');
  await signIn(page);
  await expect(banner).toBeHidden();
  expect((await api.post('/api/admin/alarm/test', { data: { minutes: 60 } })).ok()).toBeTruthy();
  try {
    await page.reload();
    for (const at of PAGES) {
      await page.goto('/#' + at);
      await expect(banner, at).toBeVisible();
    }
    await expect(banner).toContainText('Probemodus');
    await checkPage(page, request, 'drill');
    await page.goto('/#settings/alarm');
    await expect(page.locator('#sTestModeOff')).toBeVisible();
    // Ending it from the note: the settings say so too, and the focus is not lost.
    await banner.getByRole('button', { name: 'Beenden' }).press('Enter');
    await expect(banner).toBeHidden();
    await expect(page.locator('#sTestModeOn')).toBeVisible();
    await expect(nav(page, 'settings')).toBeFocused();
    const m = await (await api.get('/api/admin/alarm/test')).json();
    expect(m.until > m.now).toBe(false);
  } finally {
    await api.post('/api/admin/alarm/test', { data: { minutes: 0 } });
  }
});

test('who is signed in, and signing in again on the same page', async ({ page, api, context }) => {
  await signIn(page);
  const me = await page.evaluate(async () => (await (await fetch('/api/me')).json()).username);
  await expect(page.locator('#who')).toHaveText(me);
  // The session is gone: after signing in again the page is the same, and so is what was typed.
  await page.goto('/#settings/look');
  await page.locator('#sSubtitle').fill('Noch nicht gespeichert');
  await context.clearCookies();
  for (let i = 0; i < 12; i += 1) page.expectRefused();
  await page.locator('#settingsNav [data-sub="backup"]').click();
  await expect(page.locator('#login')).toBeVisible();
  await expect(page.locator('#side')).toBeHidden();
  await page.locator('#pass').fill(process.env.UI_TEST_ADMIN);
  await page.locator('#loginForm button').click();
  await expect(page).toHaveURL(/#settings\/backup$/);
  await expect(page.locator('#bkDownload')).toBeVisible();
  await sub(page, 'settings', 'look').click();
  await expect(page.locator('#sSubtitle')).toHaveValue('Noch nicht gespeichert');
  expect((await settingsOf(api)).subtitle).not.toBe('Noch nicht gespeichert');
});

test('changing the page never drops changes without asking', async ({ page, api }) => {
  const before = await settingsOf(api);
  try {
    await signIn(page);
    await page.goto('/#settings/bar');
    await page.reload();
    await expect(page.locator('#sHeight')).toHaveValue(String(before.height_px));
    // Nothing changed: no question.
    await nav(page, 'monitoring').click();
    await nav(page, 'settings').click();
    expect(page.dialogs).toEqual([]);
    await page.locator('#sHeight').fill('77');
    // The other pages of the settings keep the change.
    await sub(page, 'settings', 'look').click();
    await sub(page, 'settings', 'bar').click();
    await expect(page.locator('#sHeight')).toHaveValue('77');
    expect(page.dialogs).toEqual([]);
    // No: stays, also with Back; address and page still fit together.
    sayNo(page);
    await nav(page, 'incidents').click();
    expect(page.dialogs).toEqual([UNSAVED]);
    await expect(page).toHaveURL(/#settings\/bar$/);
    await page.evaluate(() => { location.hash = '#incidents'; });
    await expect.poll(() => page.dialogs.length).toBe(2);
    await expect(page).toHaveURL(/#settings\/bar$/);
    await expect(page.locator('#sHeight')).toBeVisible();
    await expect(page.locator('#sHeight')).toHaveValue('77');
    // Yes: gone, and the next page does not ask again.
    sayYes(page);
    await nav(page, 'incidents').click();
    await expect(page.locator('#tab-incidents')).toBeVisible();
    expect(page.dialogs.length).toBe(3);
    await nav(page, 'settings').click();
    await expect(page.locator('#sHeight')).toHaveValue(String(before.height_px));
    // The standard settings of the silent alarm, with a recipient only typed in.
    await page.goto('/#rules/alarm');
    await page.locator('#sAlarmTargets select').selectOption('host');
    await page.locator('#sAlarmTargets input[list]').fill('PC-HALB-*');
    sayNo(page);
    await sub(page, 'rules', 'monitoring').click();
    expect(page.dialogs.length).toBe(4);
    await expect(page.locator('#alarmStandardForm')).toBeVisible();
    // Saved: no question any more.
    await page.locator('#arSave').click();
    await expect(page.locator('#arMsg')).toHaveText('Gespeichert.');
    await sub(page, 'rules', 'monitoring').click();
    await expect(page.locator('#ruleForm')).toBeVisible();
    expect(page.dialogs.length).toBe(4);
    // A message being written stays while another page is looked at.
    await nav(page, 'incidents').click();
    await page.locator('#messageNew').click();
    await page.locator('#iTitle').fill('Halb fertig');
    await nav(page, 'deploy').click();
    await nav(page, 'incidents').click();
    await expect(page.locator('#iTitle')).toHaveValue('Halb fertig');
    expect(page.dialogs.length).toBe(4);
    // Closing or reloading the page would drop it: the browser asks.
    sayYes(page);
    await page.reload();
    expect(page.dialogs.length).toBe(5);
  } finally {
    await put(api, before);
  }
});

test('a rule being written is not replaced by a proposal without asking', async ({ page, api }) => {
  expect((await api.delete('/api/admin/inbound')).ok()).toBeTruthy();
  const quiet = await (await api.post('/api/admin/integrations', { data: { name: 'Klicktest Vorschlag', unmatched: 'ignore', delay_seconds: 0 } })).json();
  try {
    await api.post('/api/hooks/' + quiet.token, { data: { status: 'DOWN', host: 'klicktest-x', title: 'X' } });
    await signIn(page);
    await page.goto('/#rules/monitoring');
    await page.locator('#rPattern').fill('meine/regel');
    await nav(page, 'monitoring').click();
    expect(page.dialogs).toEqual([]);
    const entry = page.locator('#inbound .entry.dropped');
    await entry.locator('.toggle').click();
    sayNo(page);
    await page.locator('#inbound .entry.dropped + .detail').getByRole('button', { name: 'Regel daraus machen' }).click();
    await expect.poll(() => page.dialogs).toEqual([UNSAVED]);
    await expect(page).toHaveURL(/#monitoring$/);
    await nav(page, 'rules').click();
    await expect(page.locator('#rPattern')).toHaveValue('meine/regel');
    await page.locator('#rPattern').fill('');
  } finally {
    await api.delete('/api/admin/integrations/' + quiet.integration.id);
  }
});

// The card of the silent alarm is split: each half saves only its own fields.
test('standard settings of the silent alarm stand with its rules', async ({ page, api }) => {
  const before = await settingsOf(api);
  try {
    await signIn(page);
    await page.goto('/#rules/alarm');
    await page.reload();
    const form = page.locator('#alarmStandardForm');
    await expect(form.locator('#sAlarmFallback')).toHaveValue(before.alarm_fallback);
    // Meanwhile another admin changes something else: saving here leaves it alone.
    await put(api, { subtitle: 'Von nebenan', alarm_minutes: 7 });
    await form.locator('#sAlarmTargets select').selectOption('team');
    await form.locator('#sAlarmTargets').getByRole('checkbox', { name: 'EDV' }).check();
    await form.locator('#sAlarmFallback').selectOption('off');
    await form.locator('#sAlarmStepAdd').click();
    await form.locator('.step select').first().selectOption('all');
    await page.locator('#arSave').click();
    await expect(page.locator('#arMsg')).toHaveText('Gespeichert.');
    expect(await settingsOf(api)).toMatchObject({ subtitle: 'Von nebenan', alarm_minutes: 7, alarm_targets: ['team:EDV'], alarm_fallback: 'off',
      alarm_escalation: [{ minutes: 5, all: true, targets: [] }] });
    // The other half, by its link; saving there leaves the recipients alone.
    await nav(page, 'settings').click();
    await sub(page, 'settings', 'alarm').click();
    await expect(page.locator('#sAlarmMinutes')).toHaveValue('7');
    await page.locator('#sAlarmEnabled').uncheck();
    await page.locator('#setSave').click();
    await expect(page.locator('#settingsMsg')).toHaveText('Gespeichert.');
    expect(await settingsOf(api)).toMatchObject({ alarm_enabled: false, alarm_targets: ['team:EDV'], alarm_fallback: 'off' });
    await page.getByRole('link', { name: 'Zu den Regeln' }).click();
    await expect(page).toHaveURL(/#rules\/alarm$/);
    await expect(page.locator('#alarmRulesOff')).toBeVisible();
    await page.getByRole('link', { name: 'Zur Einstellung' }).click();
    await expect(page.locator('#sAlarmEnabled')).toBeVisible();
    // A refused save: the reason at the button, the entries stay.
    await page.goto('/#rules/alarm');
    await page.locator('#sAlarmTargets select').selectOption('computer');
    await page.locator('#sAlarmFallback').selectOption('targets');
    await page.route('**/api/admin/settings', (route) => (route.request().method() === 'PUT' ? route.fulfill({ status: 400, body: 'nope' }) : route.continue()));
    page.expectRefused();
    await page.locator('#arSave').click();
    await expect(page.locator('#arMsg')).toHaveText('nope');
    await expect(page.locator('#sAlarmFallback')).toHaveValue('targets');
    await page.unroute('**/api/admin/settings');
  } finally {
    await put(api, before);
  }
});

test('the server is gone: a note on top, entries and data stay', async ({ page, api }) => {
  const before = await settingsOf(api);
  try {
    await signIn(page);
    await page.goto('/#rules/alarm');
    await page.reload();
    await expect(page.locator('#sAlarmFallback')).toHaveValue(before.alarm_fallback);
    const note = page.locator('#serverGone');
    await expect(note).toBeHidden();
    await page.locator('#sAlarmFallback').selectOption('off');
    // As a reverse proxy answers while the container restarts.
    let gone = true;
    await page.route('**/api/**', (route) => (gone ? route.fulfill({ status: 502, contentType: 'text/html', body: '<h1>Bad gateway</h1>' }) : route.continue()));
    page.removeAllListeners('console'); // the browser logs every one of these answers
    await page.locator('#arSave').click();
    await expect(page.locator('#arMsg')).toHaveText('Der Server antwortet nicht.');
    await expect(note).toContainText(/^Der Server antwortet nicht\. Du siehst den Stand von \d\d\.\d\d\.\d\d, \d\d:\d\d\.$/);
    await expect(page.locator('#sAlarmFallback')).toHaveValue('off');
    // Back again: the note goes on its own, the entry is still there and can be saved.
    gone = false;
    await expect(note).toBeHidden({ timeout: 15_000 });
    await expect(page.locator('#sAlarmFallback')).toHaveValue('off');
    await page.locator('#arSave').click();
    await expect(page.locator('#arMsg')).toHaveText('Gespeichert.');
    await page.unrouteAll({ behavior: 'ignoreErrors' });
  } finally {
    await put(api, before);
  }
});

// What the hub does through /ext.js: page, recipient kind and details under a message.
test('an add-on keeps its page, its recipients and its details', async ({ page, api }) => {
  await clear(api);
  expect((await api.post('/api/admin/incidents', { data: { title: 'Klicktest Erweiterung', severity: 'info' } })).ok()).toBeTruthy();
  await page.route('**/api/meta', async (route) => {
    const r = await route.fetch();
    await route.fulfill({ response: r, json: { ...(await r.json()), script: true } });
  });
  await page.route('**/ext.js', (route) => route.fulfill({ contentType: 'text/javascript', body: `
    window.loads = 0;
    Notiflag.extend({
      tab: { id: 'customers', label: 'Kunden', render: (s) => s.append(Notiflag.h('p', { id: 'extText' }, 'Seite der Erweiterung')), load: () => { window.loads += 1; }, every: 1 },
      kinds: [{ kind: 'customer', label: 'Kunde', options: () => ['nord'], placeholder: 'nord', labelFor: (v) => 'Kunde ' + v }],
      incidentMeta: () => ['Angabe der Erweiterung'],
    });` }));
  try {
    await signIn(page);
    await expect(page.locator('#nav button')).toHaveText(['Meldungen', 'Monitoring', 'Regeln', 'Kunden', 'Computer', 'Einstellungen']);
    expect(await page.evaluate(() => document.querySelector('#tab-deploy').previousElementSibling.id)).toBe('tab-customers');
    await expect(page.locator('#active .item', { hasText: 'Klicktest Erweiterung' })).toContainText('Angabe der Erweiterung');
    // Its recipient kind, and nothing is sent without a chosen recipient.
    await page.locator('#messageNew').click();
    await expect(page.locator('#iTargets .chips')).toContainText('Noch niemand gewählt');
    await expect(page.locator('#iTiles button span').first()).toHaveText('Nur Rechner direkt an diesem Hub');
    await page.locator('#iTitle').fill('Klicktest Kunde');
    await expect(page.locator('#iSend')).toHaveAttribute('aria-disabled', 'true');
    await page.locator('#iTargets select').selectOption('customer');
    await page.locator('#iTargets input[list]').fill('nord');
    await page.locator('#iTargets').getByRole('button', { name: '+' }).click();
    await expect(page.locator('#iTargets .chip')).toContainText('Kunde nord');
    // Together with this hub's own computers: named to the server, not an empty list. No question: that is not everyone.
    await page.locator('#iTiles button').first().click();
    const sent = page.waitForRequest((q) => q.method() === 'POST' && q.url().endsWith('/api/admin/incidents'));
    await page.route('**/api/admin/incidents', (route) => (route.request().method() === 'POST' ? route.fulfill({ json: {} }) : route.continue()));
    await page.locator('#iSend').click();
    expect((await sent).postDataJSON().targets).toEqual(['host:*', 'customer:nord']);
    await expect(page.locator('#homeMsg')).toHaveText('Gesendet.');
    expect(page.dialogs).toEqual([]);
    await nav(page, 'customers').click();
    await expect(page).toHaveURL(/#customers$/);
    await expect(page.locator('#extText')).toBeVisible();
    await expect.poll(() => page.evaluate(() => window.loads)).toBeGreaterThan(1);
    await nav(page, 'deploy').click();
    await expect(page.locator('#extText')).toBeHidden();
    await page.goBack();
    await expect(page.locator('#extText')).toBeVisible();
    await page.unrouteAll({ behavior: 'ignoreErrors' });
  } finally {
    await clear(api);
  }
});

// Contrast of everything readable in the menu, on the colours customers may choose.
test('the menu stays readable on every brand colour', async ({ page, api }) => {
  const before = await settingsOf(api);
  expect((await api.post('/api/admin/alarm/test', { data: { minutes: 0 } })).ok()).toBeTruthy();
  try {
    await signIn(page);
    for (const color of ['#1f3a5f', '#ffffff', '#ffd400', '#7a7a7a', '#767676', '#e30613', '#8bc34a', '#00a0e3', '#000000']) {
      await put(api, { color });
      await page.reload();
      await expect(page.locator('#who')).not.toBeEmpty();
      const low = await page.evaluate(() => {
        // One entry as with an open silent alarm.
        document.querySelector('#nav [data-tab="deploy"]').classList.add('alarm');
        const rgba = (c) => { const [r, g, b, a = 1] = c.match(/[\d.]+/g).map(Number); return [r, g, b, a]; };
        const over = (top, under) => [0, 1, 2].map((i) => top[i] * top[3] + under[i] * (1 - top[3]));
        const lum = (c) => c.slice(0, 3).map((v) => (v /= 255) <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4).reduce((s, v, i) => s + v * [0.2126, 0.7152, 0.0722][i], 0);
        const out = [];
        for (const el of document.querySelectorAll('#side h1, #side p, #side button, #side small, #side #who')) {
          if (!el.checkVisibility() || !el.textContent.trim()) continue;
          const chain = []; let opacity = 1;
          for (let n = el; n && n.id !== 'tab'; n = n.parentElement) { chain.unshift(rgba(getComputedStyle(n).backgroundColor)); opacity *= Number(getComputedStyle(n).opacity); if (n.id === 'side') break; }
          const bg = chain.reduce((under, c) => over(c, under), [255, 255, 255]);
          const ink = rgba(getComputedStyle(el).color); ink[3] *= opacity;
          const [a, b] = [lum(over(ink, bg)), lum(bg)].sort((x, y) => y - x);
          const ratio = (a + 0.05) / (b + 0.05);
          if (ratio < 4.5) out.push(`${el.tagName} "${el.textContent}" ${ratio.toFixed(2)}`);
        }
        return out;
      });
      expect(low, color).toEqual([]);
      if (color === '#ffd400') await page.locator('#side').screenshot({ path: test.info().outputPath('menu-yellow.png') });
    }
  } finally {
    await put(api, before);
  }
});

// PC and laptop: 1366 x 768 and half a window (960 px) without scrolling sideways.
test('no page scrolls sideways at 1366 and 960 pixels', async ({ page, api }) => {
  await signIn(page);
  const wide = [];
  for (const [width, height] of [[1366, 768], [960, 768]]) {
    await page.setViewportSize({ width, height });
    for (const at of PAGES) {
      await page.goto('/#' + at);
      await page.waitForLoadState('networkidle');
      const w = await page.evaluate(() => document.documentElement.scrollWidth);
      if (w > width) wide.push(`${at} at ${width}: ${w}`);
    }
  }
  expect(wide).toEqual([]);
});
