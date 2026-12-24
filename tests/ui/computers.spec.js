// The computers: one list with filters by what a computer does, sorting, the computer chosen beside it,
// and the page that explains the installation without showing the client token.
const { test, expect, signIn, checkPage } = require('./fixtures');

const NOW = 1766500000;
const pc = (computer, user, version, ago, more) => ({ computer, user, version, last_seen: NOW - ago, signed_off_at: 0, entra: false, ...more });
const answer = () => ({ now: NOW, msi_version: '0.13.10', entra_min_version: null, server_version: '0.13.10', computers: [
  pc('pc-10', 'FIRMA\\anna', '0.13.10', 90), pc('pc-2', 'FIRMA\\ben', '0.13.9', 20), pc('pc-3', 'FIRMA\\carla', '0.9.30', 1200),
  pc('pc-4', '', '0.13.10', 4000, { signed_off_at: NOW - 4000 }), pc('pc-5', 'FIRMA\\dora', '', 91),
] });
async function put(page, list) {
  // The groups come only when asked for, the details only for the computer chosen.
  await page.route(/\/api\/admin\/computers(\?|$)/, (route) => route.fulfill({ json: route.request().url().includes('groups=1') ? list
    : { ...list, computers: list.computers.map(({ groups, ...c }) => c) } }));
  await page.route('**/api/admin/computers/*', (route) => {
    const c = list.computers.find((x) => x.computer === decodeURIComponent(route.request().url().split('/').pop()));
    const connected = c.last_seen > c.signed_off_at && NOW - c.last_seen <= 90;
    return route.fulfill({ json: { ...c, now: NOW, connected, users: (c.detail || [{ user: c.user.split('\\').pop(), entra: false, groups: [], shows: [] }]) } });
  });
  await page.route('**/api/admin/overdue', (route) => route.fulfill({ json: { now: NOW, minutes: 5, active: 4, computers: list.computers.filter((c) => c.computer === 'pc-3').map((c) => ({ ...c, groups: [] })) } }));
}
const names = (page) => page.locator('#computers .pc');
const state = (page, x) => page.locator(`#cStates [data-state=${x}]`);

test('one list of computers: states, filters, sorting', async ({ page, request }) => {
  const list = answer();
  await put(page, list);
  await signIn(page);
  await page.goto('/#deploy/overview');
  // By name, with numbers in their order; the states as the server's data gives them.
  await expect(names(page)).toHaveText(['PC-2', 'PC-3', 'PC-4', 'PC-5', 'PC-10']);
  const text = (n) => page.locator('#computers tr', { has: page.getByRole('button', { name: n, exact: true }) }).locator('td').nth(2);
  await expect(text('PC-10')).toHaveText('Verbunden'); // 90 seconds are still connected
  await expect(text('PC-3')).toHaveText(/^Meldet sich nicht · /);
  await expect(text('PC-4')).toHaveText(/^Abgemeldet · /);
  await expect(text('PC-5')).toHaveText(/^Zuletzt gesehen /);
  for (const [x, n] of [['all', 5], ['on', 2], ['overdue', 1], ['off', 1], ['old', 2]]) {
    await expect(state(page, x).locator('b')).toHaveText(String(n));
    await state(page, x).click();
    await expect(names(page)).toHaveCount(n);
    await expect(state(page, x)).toHaveAttribute('aria-pressed', 'true');
    await expect(page.locator('#odTools')).toBeVisible({ visible: x === 'overdue' });
  }
  await state(page, 'all').click();
  await checkPage(page, request, 'list of computers');
  // The version is sorted by its numbers, the oldest first; unknown ones before that.
  const head = (by) => page.locator(`.pclist th[data-by=${by}]`);
  await head('version').getByRole('button').click();
  await expect(head('version')).toHaveAttribute('aria-sort', 'ascending');
  await expect(names(page)).toHaveText(['PC-5', 'PC-3', 'PC-2', 'PC-4', 'PC-10']);
  await head('version').getByRole('button').click();
  await expect(head('version')).toHaveAttribute('aria-sort', 'descending');
  await expect(names(page).last()).toHaveText('PC-5');
  await head('user').getByRole('button').click();
  await expect(names(page)).toHaveText(['PC-10', 'PC-2', 'PC-3', 'PC-5', 'PC-4']);
  await head('state').getByRole('button').click();
  await expect(names(page)).toHaveText(['PC-2', 'PC-10', 'PC-3', 'PC-5', 'PC-4']);
  // Nothing found and nothing there are two different things.
  await page.locator('#cFilter').fill('gibt es nicht');
  await expect(page.locator('#computers')).toHaveText('Kein Computer passt dazu.');
  list.computers = [];
  await page.reload();
  await expect(page.locator('#computers')).toContainText('Noch kein Computer hat sich verbunden.');
  await page.locator('#computers a').click();
  await expect(page).toHaveURL(/#deploy\/install$/);
  await page.unrouteAll({ behavior: 'ignoreErrors' });
});

test('the computer chosen, and what the refresh leaves alone', async ({ page }) => {
  await page.clock.install();
  const list = answer();
  for (let n = 100; n < 160; n += 1) list.computers.push(pc('pc-' + n, 'x', '0.13.10', 20));
  await put(page, list);
  await signIn(page);
  await page.goto('/#deploy/overview');
  const one = page.getByRole('button', { name: 'PC-150', exact: true }), box = page.locator('#pcBox');
  await one.click();
  await expect(page.locator('#pcName')).toHaveText('PC-150');
  await expect(one).toHaveAttribute('aria-pressed', 'true');
  await expect(one).toBeFocused();
  const scroll = () => page.locator('.pcdesk .table').evaluate((el) => el.scrollTop);
  const before = await scroll();
  expect(before).toBeGreaterThan(0);
  // The list comes anew every 15 seconds: focus and place stay, and so does a time being typed.
  Object.assign(list.computers.find((c) => c.computer === 'pc-150'), { user: 'FIRMA\\emil' });
  await page.clock.runFor(16_000);
  await expect(page.locator('#pcFacts')).toContainText('emil');
  await expect(one).toBeFocused();
  expect(await scroll()).toBe(before);
  await state(page, 'overdue').click();
  await page.locator('#odMinutes').fill('17');
  const again = page.waitForResponse('**/api/admin/overdue');
  await page.clock.runFor(16_000);
  await again;
  await expect(page.locator('#odMinutes')).toHaveValue('17');
  await state(page, 'all').click();
  await box.getByRole('button', { name: 'Schließen' }).click();
  await expect(box).toBeHidden();
  await expect(one).toBeFocused();
  // A message to it: the recipient is filled in, a message already begun stays and keeps its recipients.
  await one.click();
  await page.locator('#pcSend').click();
  await expect(page).toHaveURL(/#incidents\/new$/);
  await expect(page.locator('#iTitle')).toBeFocused();
  await expect(page.locator('#iTargets .chip')).toHaveText(/pc-150/i);
  await page.locator('#iTitle').fill('Halb fertig');
  await page.goBack();
  await page.getByRole('button', { name: 'PC-2', exact: true }).click();
  await page.locator('#pcSend').click();
  await expect(page.locator('#iTitle')).toHaveValue('Halb fertig');
  await expect(page.locator('#iTargets .chip')).toHaveCount(2);
  // Half a window: the computer takes the place of the list.
  await page.setViewportSize({ width: 960, height: 768 });
  await page.goBack();
  await expect(page.locator('#computers')).toBeHidden();
  await box.getByRole('button', { name: 'Zur Liste' }).click();
  await expect(page.getByRole('button', { name: 'PC-2', exact: true })).toBeFocused();
  await page.unrouteAll({ behavior: 'ignoreErrors' });
});

test('why a computer is away, its groups, and a terminal server with its users', async ({ page, request, api }) => {
  const team = await (await api.post('/api/admin/teams', { data: { name: 'Lager G', targets: ['host:TS*'] } })).json();
  const list = answer(), LAGER = 'team:Lager G', SALES = 'team:Vertrieb G';
  const mail = { id: 'm', title: 'E-Mail gestört', severity: 'error', status: 'active' };
  const away = (name, reason, ago) => pc(name, 'FIRMA\\kim', '0.14.1', ago, { signed_off_at: NOW - ago + 1, off_reason: reason, groups: [{ target: LAGER, users: 1 }] });
  list.computers = [
    away('pc-out', 'signout', 500), away('pc-off', 'shutdown', 400), away('pc-nap', 'sleep', 300), away('pc-old', '', 200),
    pc('pc-3', 'FIRMA\\carla', '0.13.10', 1200, { groups: [] }),
    pc('pc-1', 'FIRMA\\anna', '0.14.1', 5, { groups: [{ target: SALES, users: 1 }], detail: [{ user: 'anna', entra: false, groups: [SALES], shows: [mail, { ...mail, id: 'n', title: 'Drucker', status: 'resolved' }] }] }),
    pc('ts01', 'FIRMA\\ben', '0.14.1', 5, { terminal: true, users: ['ben', 'eva', 'udo'], groups: [{ target: LAGER, users: 3 }, { target: SALES, users: 1 }],
      detail: [{ user: 'ben', entra: false, groups: [LAGER], shows: [] }, { user: 'eva', entra: false, groups: [LAGER, SALES], shows: [mail] }, { user: 'udo', entra: false, groups: [LAGER], shows: [] }] }),
    pc('ts02', 'FIRMA\\ben', '0.14.1', 600, { terminal: true, users: [], groups: [], signed_off_at: NOW - 600, off_reason: 'signout' }),
  ];
  list.msi_version = null;
  await put(page, list);
  await signIn(page);
  await page.goto('/#deploy/overview');
  const row = (n) => page.locator('#computers tr', { has: page.getByRole('button', { name: n, exact: true }) }).first();
  for (const [n, text] of [['PC-OUT', 'Abgemeldet'], ['PC-OFF', 'Ausgeschaltet'], ['PC-NAP', 'Ruhezustand'], ['PC-OLD', 'Abgemeldet'], ['PC-1', 'Verbunden']]) {
    await expect(row(n).locator('.st')).toHaveText(text); // a client that gives no reason: signed off
  }
  await state(page, 'off').click();
  await expect(names(page)).toHaveText(['PC-NAP', 'PC-OFF', 'PC-OLD', 'PC-OUT', 'TS02']);
  await state(page, 'terminal').click();
  await expect(names(page)).toHaveText(['TS01', 'TS02']);
  await expect(row('TS01')).toContainText('Terminalserver');
  await expect(row('TS01').locator('td').nth(1)).toHaveText('3 Benutzer');
  // One line, found by each of its users.
  await state(page, 'all').click();
  await page.locator('#cFilter').fill('udo');
  await expect(names(page)).toHaveText(['TS01']);
  await page.locator('#cFilter').fill('');
  // By group, whatever the state; a terminal server says how many of its users belong there.
  await page.locator('#odGroup').selectOption('groups');
  await expect(page.locator('#computers tr.group')).toHaveText(['Benachrichtigungsgruppe: Lager G (5)', 'Benachrichtigungsgruppe: Vertrieb G (2)', 'In keiner Gruppe, die als Empfänger dient (2)']);
  await expect(page.locator('#computers')).toContainText('1 von 3 Benutzern');
  await expect(page.locator('#cCount')).toContainText('unter jeder Gruppe');
  await page.locator('#odGroup').selectOption('');
  // A PC: its groups and what it shows.
  const box = page.locator('#pcBox'), more = page.locator('#pcMore'), hint = page.locator('#pcHint');
  await row('PC-1').getByRole('button').click();
  await expect(more).toContainText('Vertrieb G');
  await expect(more.locator('.sees')).toHaveText(['Störung: E-Mail gestört', 'Behoben: Drucker']);
  await expect(hint).toBeHidden();
  await row('PC-NAP').getByRole('button').click();
  await expect(hint).toHaveText('Meldet sich nach dem Aufwachen wieder.');
  await expect(more.locator('.sees')).toHaveText('Nichts');
  await row('PC-OFF').getByRole('button').click();
  await expect(hint).toHaveText('Ordentlich heruntergefahren.');
  await row('PC-3').getByRole('button').click();
  await expect(more.locator('.sees')).toHaveText('Unbekannt, er antwortet nicht');
  await expect(more).toContainText('In keiner Gruppe, die als Empfänger dient');
  // The terminal server: per user, and a group leads to its page.
  await row('TS02').getByRole('button').click();
  await expect(more).toContainText('Niemand ist angemeldet.');
  await row('TS01').getByRole('button').click();
  await expect(more.locator('.usercard')).toHaveCount(3);
  await expect(more.locator('.usercard').nth(0)).toContainText('Alles ruhig');
  await expect(more.locator('.usercard').nth(1)).toContainText('Störung: E-Mail gestört');
  await expect(more).toContainText('Gruppen gelten je Benutzer');
  await checkPage(page, request, 'terminal server');
  await more.getByRole('button', { name: 'Lager G' }).first().click();
  await expect(page).toHaveURL(/#deploy\/groups$/);
  await expect(page.locator('#tName')).toHaveValue('Lager G');
  await page.unrouteAll({ behavior: 'ignoreErrors' });
  await api.delete('/api/admin/teams/' + team.id);
});

test('the server itself: a new computer, its goodbye and its way back', async ({ page, request, api }) => {
  const headers = { Authorization: `Bearer ${process.env.UI_TEST_CLIENT}` };
  const contact = (params) => request.get('/api/client/state', { params, headers }), bye = (params) => request.post('/api/client/bye', { params, headers });
  const who = { user: 'FIRMA\\gerda', computer: 'PC-G-NEU', version: '0.14.0', terminal: '0' };
  await contact(who);
  const one = async (name = 'PC-G-NEU') => { const r = await api.get('/api/admin/computers/' + name); return r.ok() ? r.json() : { status: r.status() }; };
  await expect.poll(async () => (await one()).connected, { timeout: 10000 }).toBe(true);
  expect(await one()).toMatchObject({ computer: 'pc-g-neu', terminal: false, off_reason: '', users: [{ user: 'gerda' }] });
  expect(await one('PC-GIBT-ES-NICHT')).toEqual({ status: 404 });
  await signIn(page);
  await page.goto('/#deploy/install');
  await expect(page.locator('#dRecent')).toContainText('PC-G-NEU');
  await page.goto('/#deploy/overview');
  const st = page.locator('#computers tr', { hasText: 'PC-G-NEU' }).locator('.st');
  const shows = async (text) => { await page.reload(); await expect(st).toHaveText(text); };
  for (const [reason, text] of [['sleep', 'Ruhezustand'], ['shutdown', 'Ausgeschaltet'], ['signout', 'Abgemeldet'], ['nonsense', 'Abgemeldet'], [undefined, 'Abgemeldet']]) {
    expect((await bye({ ...who, ...(reason && { reason }) })).ok()).toBeTruthy();
    await shows(text);
    await page.waitForTimeout(1100); // times are kept in seconds: a contact counts from the next one on
    await contact(who);
    await expect.poll(async () => (await one()).connected, { timeout: 10000 }).toBe(true);
    await shows('Verbunden');
  }
  // A terminal server of its own accord; an older client that says nothing leaves that alone.
  await contact({ user: 'a', computer: 'TS-G', version: '0.14.0', terminal: '1' });
  await contact({ user: 'b', computer: 'TS-G', version: '0.13.3' });
  await expect.poll(async () => { const c = await one('ts-g'); return [c.terminal, (c.users || []).map((u) => u.user).sort()]; }, { timeout: 10000 }).toEqual([true, ['a', 'b']]);
  await page.locator('#cStates [data-state=terminal]').click();
  await page.reload();
  await expect(page.locator('#computers tr', { hasText: 'TS-G' })).toContainText('2 Benutzer');
});

test('installation: three ways, and the client token is only copied', async ({ page, request, context }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  const token = process.env.UI_TEST_CLIENT, clip = () => page.evaluate(() => navigator.clipboard.readText());
  await page.route('**/api/admin/deploy', async (route) => {
    const r = await route.fetch();
    await route.fulfill({ response: r, json: { ...(await r.json()), has_msi: true, msi_version: '0.13.10' } });
  });
  await signIn(page);
  await page.goto('/#deploy/install');
  await expect(page.locator('#dVersion')).toHaveText('Installer auf dem Server 0.13.10');
  await expect(page.locator('#dPackage')).toHaveAttribute('href', /client-package\.zip\?server=http/);
  await expect(page.locator('#dInstall')).toContainText('CLIENTTOKEN=\u2022\u2022');
  await page.locator('[data-copy=dInstall]').click();
  expect(await clip()).toBe(`msiexec /i Notiflag.msi SERVERURL=${process.env.UI_TEST_BASE} CLIENTTOKEN=${token} /qn`);
  const way = (x) => page.locator(`#dWays input[value=${x}]`);
  await way('gpo').check();
  await expect(page.locator('#dMst')).toBeVisible();
  await expect(page.locator('#dInstall')).toBeHidden();
  await expect(page.locator('#dPackage')).toBeHidden();
  await way('one').check();
  await expect(page.locator('#dPackage')).toBeVisible();
  await page.locator('[data-copy=dScript]').click();
  expect(await clip()).toContain(`-Token '${token}'`);
  await page.locator('[data-copy=dUninstall]').click();
  expect(await clip()).toBe('msiexec /x Notiflag.msi /qn');
  // Nowhere on the page, whichever way is shown.
  expect(await page.locator('#tab-deploy').evaluate((el) => el.outerHTML)).not.toContain(token);
  await checkPage(page, request, 'installation');
  await page.getByRole('link', { name: 'Zur Übersicht' }).click();
  await expect(page).toHaveURL(/#deploy\/overview$/);
  await page.unrouteAll({ behavior: 'ignoreErrors' });
});
