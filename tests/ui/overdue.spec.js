// Computers that stopped reporting (0.13): the goodbye of the client, the overview API, the quiet
// line on the start page and the list with grouping. Computers that are really overdue need more
// than five quiet minutes, so the drawing is checked with an answer of the server put in place
// (the rule itself is tested in overdue.rs).
const { test, expect, signIn, checkPage } = require('./fixtures');

test('computers that stopped reporting', async ({ page, request, api }) => {
  const client = { Authorization: `Bearer ${process.env.UI_TEST_CLIENT}` };
  const params = { user: 'FIRMA\\anna', computer: 'PC-OD-1' };
  // The goodbye needs the client token, like every client request.
  expect((await request.post('/api/client/bye', { params })).status()).toBe(401);
  expect((await request.get('/api/client/state', { params, headers: client })).ok()).toBeTruthy();
  expect((await request.post('/api/client/bye', { params, headers: client })).ok()).toBeTruthy();
  // Nobody is overdue right after a contact; the time is a setting with limits.
  const first = await (await api.get('/api/admin/overdue')).json();
  expect(first).toMatchObject({ minutes: 5, computers: [] });
  const settings = await (await api.get('/api/admin/settings')).json();
  expect(settings.overdue_minutes).toBe(5);
  const put = async (m) => (await (await api.put('/api/admin/settings', { data: { ...settings, overdue_minutes: m } })).json()).overdue_minutes;
  expect([await put(1), await put(500), await put(5)]).toEqual([2, 60, 5]);

  // No note while every computer reports.
  await signIn(page);
  await page.goto('/#incidents');
  await page.reload();
  const note = page.locator('#overdueNote');
  await expect(page.locator('#tab-incidents')).toBeVisible();
  await expect(note).toBeHidden();

  // Three went quiet together at 10:31, one is in no group used as recipient.
  const at = (h, m) => Math.floor(new Date(2026, 11, 20, h, m).getTime() / 1000);
  const answer = {
    minutes: 5, now: at(10, 45), active: 40, computers: [
      { computer: 'pc-fin-01', user: 'FIRMA\\anna', version: '0.13.0', last_seen: at(10, 31), groups: ['team:Buchhaltung'] },
      { computer: 'pc-fin-02', user: 'FIRMA\\ben', version: '0.13.0', last_seen: at(10, 32), groups: ['team:Buchhaltung'] },
      { computer: 'pc-lager-07', user: '', version: '', last_seen: at(10, 33), groups: [] },
    ],
  };
  await page.route('**/api/admin/overdue', (route) => route.fulfill({ json: answer }));
  await page.route(/\/api\/admin\/computers(\?|$)/, (route) => route.fulfill({ json: { now: answer.now, msi_version: null, entra_min_version: null, server_version: '0.13.0',
    computers: answer.computers.map(({ groups, ...c }) => ({ ...c, signed_off_at: 0, entra: false, ...(route.request().url().includes('groups=1') && { groups: groups.map((target) => ({ target, users: 1 })) }) })) } }));
  await page.reload();
  // Sober: a line in the colours of the page, no red, a link to the list.
  await expect(note).toHaveText(/^3 Computer haben sich seit 10:31 nicht mehr gemeldet · Liste anzeigen$/);
  await expect(note).not.toHaveClass(/error|alarm/);
  await note.getByRole('button', { name: 'Liste anzeigen' }).click();
  await expect(page).toHaveURL(/#deploy\/overview$/);
  // The one list of computers, narrowed to those that do not report.
  await expect(page.locator('#cStates [data-state=overdue]')).toHaveAttribute('aria-pressed', 'true');
  await expect(page.locator('#cStates [data-state=overdue] b')).toHaveText('3');
  await expect(page.locator('#cCount')).toContainText('3 von 40 Computern, die in den letzten 24 Stunden aktiv waren');
  const rows = page.locator('#computers tr');
  await expect(rows).toHaveCount(3);
  await expect(rows.nth(2)).toContainText('PC-LAGER-07');
  await expect(rows.nth(2)).toContainText('unbekannt');
  // Grouped by the groups the server knows for the last user; the rest at the end.
  await page.locator('#odGroup').selectOption('groups');
  await expect(rows).toHaveCount(5);
  await expect(rows.nth(0)).toHaveText(/Buchhaltung \(2\)/);
  await expect(rows.nth(3)).toHaveText('In keiner Gruppe, die als Empfänger dient (1)');
  await expect(page.locator('#odMinutes')).toHaveValue('5');
  await checkPage(page, request, 'overdue list');

  // Spread over more than a quarter of an hour: no single time.
  answer.computers[2].last_seen = at(9, 0);
  answer.computers.pop();
  answer.computers.push({ computer: 'pc-x', user: 'x', version: '0.13.0', last_seen: at(9, 0), groups: [] });
  await page.goto('/#incidents');
  await page.reload(); // the start page asks at most every 30 seconds
  await expect(note).toHaveText(/^3 Computer melden sich nicht mehr · /);
  answer.computers = answer.computers.slice(0, 1);
  await page.reload();
  await expect(note).toHaveText(/^1 Computer hat sich seit 10:31 nicht mehr gemeldet · /);
  await page.unroute('**/api/admin/overdue');
  await page.unroute(/\/api\/admin\/computers(\?|$)/);

  // The time is saved from the list.
  await page.goto('/#deploy');
  await page.locator('#cStates [data-state=overdue]').click();
  await page.locator('#odMinutes').fill('15');
  await page.locator('#odSave').click();
  await expect(page.locator('#odMsg')).toHaveText('Gespeichert.');
  expect((await (await api.get('/api/admin/overdue')).json()).minutes).toBe(15);
  await put(5);
});
