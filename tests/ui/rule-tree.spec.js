// Rule lists as a tree (0.12, B5): folders that open and close, moving by keyboard, by dialog and
// by dragging, actions for a folder, and the one thing that must never differ: the tree read from
// top to bottom is the order the rules are tried in.
const { test, expect, signIn, checkPage } = require('./fixtures');

const rule = (pattern, folder) => ({ pattern, title: 'Klicktest ' + pattern, folder });

async function listed(api) {
  return (await (await api.get('/api/admin/rules')).json()).rules;
}
// The rows of the list as shown: "F:<folder name>" or the pattern of a rule with its number.
async function shownRows(page) {
  return page.locator('#rules > .item').evaluateAll((rows) => rows.map((r) => (r.classList.contains('folder')
    ? 'F:' + r.dataset.folder
    : r.querySelector('strong').textContent.split(' ')[0] + ' ' + r.querySelector('code').textContent)));
}
// The tree must read like the list is tried: each rule's number is its place, in order.
async function sameOrder(page, api) {
  const rules = await listed(api);
  const numbered = (await shownRows(page)).filter((x) => !x.startsWith('F:'));
  expect(numbered).toEqual(rules.filter((r, n) => numbered.includes(`${n + 1}. ${r.pattern}`)).map((r) => `${rules.indexOf(r) + 1}. ${r.pattern}`));
  return rules;
}

test('folders: open and close, keep it, filter opens them, the order stays the one tried', async ({ page, api, request }) => {
  for (const r of [rule('klicktest-a', ''), rule('klicktest-n1', 'Nord'), rule('klicktest-s1', 'Süd'), rule('klicktest-e1', 'Nord/EDV'), rule('klicktest-n2', 'Nord')]) {
    expect((await api.post('/api/admin/rules', { data: r })).ok()).toBeTruthy();
  }
  // The server keeps a folder's rules together: n2 joins Nord, after the sub-folder EDV.
  expect((await listed(api)).map((r) => r.pattern)).toEqual(['klicktest-a', 'klicktest-n1', 'klicktest-e1', 'klicktest-n2', 'klicktest-s1']);
  await signIn(page);
  await page.evaluate(() => localStorage.clear());
  await page.goto('/#rules/monitoring');
  await page.reload();
  await expect.poll(() => shownRows(page)).toEqual(['1. klicktest-a', 'F:Nord', '2. klicktest-n1', 'F:Nord/EDV', '3. klicktest-e1', '4. klicktest-n2', 'F:Süd', '5. klicktest-s1']);
  await sameOrder(page, api);
  const nord = page.locator('#rules > .item.folder[data-folder="Nord"]');
  await expect(nord).toContainText('Regeln 2–4 · 3 Regeln');
  await checkPage(page, request, 'tree');

  // Closed, the folder shows its counts; it stays closed after a reload.
  await nord.getByRole('button', { name: 'Ordner Nord zuklappen' }).click();
  await expect.poll(() => shownRows(page)).toEqual(['1. klicktest-a', 'F:Nord', 'F:Süd', '5. klicktest-s1']);
  await page.reload();
  await expect.poll(() => shownRows(page)).toEqual(['1. klicktest-a', 'F:Nord', 'F:Süd', '5. klicktest-s1']);
  await expect(nord.getByRole('button', { name: 'Ordner Nord aufklappen' })).toHaveAttribute('aria-expanded', 'false');

  // A filter opens the folders of what it finds; "Open all" and "Close all".
  await page.locator('#rulesTools .rfilter').fill('klicktest-e1');
  await expect.poll(() => shownRows(page)).toEqual(['F:Nord', 'F:Nord/EDV', '3. klicktest-e1']);
  await page.locator('#rulesTools .rfilter').fill('');
  await page.getByRole('button', { name: 'Alle auf' }).click();
  await expect(page.locator('#rules > .item')).toHaveCount(8);
  await page.getByRole('button', { name: 'Alle zu' }).click();
  await expect.poll(() => shownRows(page)).toEqual(['1. klicktest-a', 'F:Nord', 'F:Süd']);
  await page.getByRole('button', { name: 'Alle auf' }).click();
  await checkPage(page, request, 'filter and open/close');
});

test('moving: keyboard, dialog, dragging; a warning before rules would never apply', async ({ page, api, request }) => {
  for (const r of [rule('klicktest-a', ''), rule('klicktest-n1', 'Nord'), rule('klicktest-n2', 'Nord'), rule('klicktest-s*', 'Süd'), rule('klicktest-sx', '')]) {
    expect((await api.post('/api/admin/rules', { data: r })).ok()).toBeTruthy();
  }
  await signIn(page);
  await page.evaluate(() => localStorage.clear());
  await page.goto('/#rules/monitoring');
  await page.reload();
  const row = (pattern) => page.locator('#rules > .item:not(.folder)').filter({ has: page.locator('code', { hasText: new RegExp('^' + pattern.replace(/[*?]/g, '\\$&') + '$') }) });
  const folder = (name) => page.locator(`#rules > .item.folder[data-folder="${name}"]`);
  await expect.poll(() => shownRows(page)).toEqual(['1. klicktest-a', 'F:Nord', '2. klicktest-n1', '3. klicktest-n2', 'F:Süd', '4. klicktest-s*', '5. klicktest-sx']);

  // Keyboard: Alt+↑ on a folder moves it in front of the one above, rules included.
  await folder('Nord').focus();
  await page.keyboard.press('Alt+ArrowUp');
  await expect.poll(async () => (await listed(api)).map((r) => r.pattern)).toEqual(['klicktest-n1', 'klicktest-n2', 'klicktest-a', 'klicktest-s*', 'klicktest-sx']);
  await sameOrder(page, api);
  // Within a folder: n2 one up.
  // The buttons stand at the chosen rule only.
  await expect(page.locator('#rules [data-step=up]:visible')).toHaveCount(1);
  await row('klicktest-n2').locator('.choose').click();
  await row('klicktest-n2').getByRole('button', { name: 'Hoch' }).click();
  await expect.poll(async () => (await listed(api)).map((r) => r.pattern)).toEqual(['klicktest-n2', 'klicktest-n1', 'klicktest-a', 'klicktest-s*', 'klicktest-sx']);
  // The first in its folder cannot go further up.
  await expect(row('klicktest-n2').getByRole('button', { name: 'Hoch' })).toBeDisabled();

  // Dialog: a rule into a new folder inside Nord.
  await row('klicktest-a').locator('.choose').click();
  await row('klicktest-a').getByRole('button', { name: 'Verschieben…' }).click();
  await page.locator('#moveTarget').selectOption('Nord');
  await page.locator('#moveNew').fill('EDV');
  await checkPage(page, request, 'move dialog');
  await page.locator('.askbox').getByRole('button', { name: 'Verschieben', exact: true }).click();
  await expect.poll(async () => (await listed(api)).map((r) => `${r.folder || ''}:${r.pattern}`))
    .toEqual(['Nord:klicktest-n2', 'Nord:klicktest-n1', 'Nord/EDV:klicktest-a', 'Süd:klicktest-s*', ':klicktest-sx']);
  await sameOrder(page, api);

  // Dragging a rule onto another puts it in front, in that one's folder.
  // Both in view (the browser does not scroll while dragging here), taken by the text as a
  // person would: a drag does not start on a button.
  await row('klicktest-n1').evaluate((e) => e.scrollIntoView({ block: 'start' }));
  await row('klicktest-sx').dragTo(row('klicktest-n1'), { sourcePosition: { x: 60, y: 12 }, targetPosition: { x: 60, y: 12 } });
  await expect.poll(async () => (await listed(api)).map((r) => `${r.folder || ''}:${r.pattern}`))
    .toEqual(['Nord:klicktest-n2', 'Nord:klicktest-sx', 'Nord:klicktest-n1', 'Nord/EDV:klicktest-a', 'Süd:klicktest-s*']);
  await sameOrder(page, api);

  // Süd in front of Nord: its pattern klicktest-s* then takes the place of klicktest-sx.
  // Before anything is stored, the browser asks; the answer here is yes.
  page.dialogs.length = 0;
  await folder('Süd').locator('details.menu > summary').click();
  await folder('Süd').getByRole('button', { name: 'Hoch' }).click();
  await expect.poll(() => page.dialogs.length).toBe(1);
  expect(page.dialogs[0]).toContain('Nach dem Verschieben würde 1 Regel nie greifen');
  expect(page.dialogs[0]).toContain('klicktest-sx');
  await expect.poll(async () => (await listed(api))[0].pattern).toBe('klicktest-s*');
  await expect(folder('Nord')).toContainText('1 greift nie');
  await sameOrder(page, api);
  await checkPage(page, request, 'after moving');
});

test('folder actions: off and on, keyword, rename, export, delete with undo', async ({ page, api, request }, testInfo) => {
  for (const r of [rule('klicktest-n1', 'Nord'), rule('klicktest-e1', 'Nord/EDV'), rule('klicktest-s1', 'Süd')]) {
    expect((await api.post('/api/admin/rules', { data: r })).ok()).toBeTruthy();
  }
  await signIn(page);
  await page.evaluate(() => localStorage.clear());
  await page.goto('/#rules/monitoring');
  await page.reload();
  const nord = page.locator('#rules > .item.folder[data-folder="Nord"]');
  const menu = async (f) => f.locator(':scope > .acts > details.menu > summary').click();
  await menu(nord);
  await nord.getByRole('button', { name: 'Alle ausschalten' }).click();
  await expect(nord).toContainText('2 Regeln · 2 aus');
  // No state of its own: switching a folder off switches its rules off.
  expect((await listed(api)).map((r) => r.enabled)).toEqual([false, false, true]);
  await expect(page.locator('#rulesIo > .msg')).toContainText('2 Regeln geändert.');
  await menu(nord);
  await nord.getByRole('button', { name: 'Alle einschalten' }).click();
  expect((await listed(api)).every((r) => r.enabled)).toBeTruthy();

  await menu(nord);
  await nord.getByRole('button', { name: 'Schlagwort…' }).click();
  await page.locator('#bulkTag').fill('standort-nord');
  await page.locator('#bulkTag').press('Enter');
  await expect.poll(async () => (await listed(api)).map((r) => r.tags.join(','))).toEqual(['standort-nord', 'standort-nord', '']);

  await menu(page.locator('#rules > .item.folder[data-folder="Nord/EDV"]'));
  await page.locator('#rules > .item.folder[data-folder="Nord/EDV"]').getByRole('button', { name: 'Umbenennen…' }).click();
  await page.locator('#folderName').fill('IT');
  await page.locator('#folderName').press('Enter');
  await expect.poll(async () => (await listed(api)).map((r) => r.folder)).toEqual(['Nord', 'Nord/IT', 'Süd']);

  await menu(nord);
  const [download] = await Promise.all([page.waitForEvent('download'), nord.getByRole('button', { name: 'Exportieren' }).click()]);
  const saved = testInfo.outputPath('folder.json');
  await download.saveAs(saved);
  const file = JSON.parse(require('fs').readFileSync(saved, 'utf8'));
  expect(file.rules.map((r) => `${r.folder}:${r.pattern}`)).toEqual(['Nord:klicktest-n1', 'Nord/IT:klicktest-e1']);

  page.dialogs.length = 0;
  await menu(nord);
  await nord.getByRole('button', { name: 'Löschen' }).click();
  expect(page.dialogs[0]).toBe('Ordner „Nord“ mit seinen 2 Regeln löschen?');
  await expect.poll(async () => (await listed(api)).length).toBe(1);
  await page.locator('#rulesIo > .msg .undo').click();
  await expect.poll(async () => (await listed(api)).length).toBe(3);
  await checkPage(page, request, 'folder actions');
});

test('5000 rules in folders stay quick to use', async ({ page, api }) => {
  const rules = Array.from({ length: 5000 }, (_, n) => ({
    pattern: `klicktest-${String(n).padStart(4, '0')}/*`, title: 'Klicktest', enabled: n % 7 !== 0,
    folder: n % 5 === 0 ? '' : `Standort ${n % 20}/Etage ${n % 3}`,
  }));
  const res = await api.post('/api/admin/rules/import', { data: { file: rules, mode: 'replace', apply: true } });
  expect((await res.json()).applied).toBeTruthy();
  await signIn(page);
  await page.evaluate(() => localStorage.clear());
  const timed = async (what, action, ready) => {
    const start = Date.now();
    await action();
    await ready();
    const ms = Date.now() - start;
    console.log(`${what}: ${ms} ms`);
    expect(ms, what).toBeLessThan(3000);
  };
  await timed('open the list', () => page.goto('/#rules/monitoring').then(() => page.reload()),
    () => expect(page.locator('#rules > .item').first()).toBeVisible());
  await sameOrder(page, api);
  // Closed, only the folders at the top and the rules outside any folder are rows.
  await timed('close all', () => page.getByRole('button', { name: 'Alle zu' }).click(),
    () => expect(page.locator('#rules > .item.folder[data-folder*="/"]')).toHaveCount(0));
  await timed('open one', () => page.locator('#rules > .item.folder[data-folder="Standort 1"] .fold').click(),
    () => expect(page.locator('#rules > .item.folder[data-folder="Standort 1/Etage 1"]')).toBeVisible());
  await timed('filter', () => page.locator('#rulesTools .rfilter').fill('klicktest-4999'),
    () => expect(page.locator('#rules > .item:not(.folder)')).toHaveCount(1));
  const s1 = page.locator('#rules > .item.folder[data-folder="Standort 1"]');
  await page.locator('#rulesTools .rfilter').fill('');
  await s1.locator(':scope > .acts > details.menu > summary').click();
  await timed('switch a folder off', () => s1.getByRole('button', { name: 'Alle ausschalten' }).click(),
    () => expect(page.locator('#rules > .item.folder[data-folder="Standort 1"]')).toContainText('250 aus'));
});

// Found in the click test of 17.12.: each of these once did not work.
test('click test: in front of its own folder, menus close, Alt+arrows again, start of a folder, errors seen', async ({ page, api }) => {
  for (const r of [rule('klicktest-a', ''), rule('klicktest-n1', 'Nord'), rule('klicktest-n2', 'Nord'), rule('klicktest-s1', 'Süd'), rule('klicktest-b', '')]) {
    expect((await api.post('/api/admin/rules', { data: r })).ok()).toBeTruthy();
  }
  await signIn(page);
  await page.evaluate(() => localStorage.clear());
  await page.goto('/#rules/monitoring');
  await page.reload();
  const row = (pattern) => page.locator('#rules > .item:not(.folder)').filter({ has: page.locator('code', { hasText: new RegExp('^' + pattern.replace(/[*?]/g, '\\$&') + '$') }) });
  const folder = (name) => page.locator(`#rules > .item.folder[data-folder="${name}"]`);
  const order = async () => (await listed(api)).map((r) => `${r.folder || ''}:${r.pattern}`);

  // F1: the first rule of a folder dropped on the upper half of that folder goes out, in front of it.
  await row('klicktest-n1').dragTo(folder('Nord'), { sourcePosition: { x: 60, y: 12 }, targetPosition: { x: 60, y: 3 } });
  await expect.poll(order).toEqual([':klicktest-a', ':klicktest-n1', 'Nord:klicktest-n2', 'Süd:klicktest-s1', ':klicktest-b']);
  await sameOrder(page, api);

  // F3: Alt+↓ twice, without clicking again: the focus stays on the rule.
  await row('klicktest-a').locator('.choose').focus();
  await page.keyboard.press('Alt+ArrowDown');
  await expect.poll(order).toEqual([':klicktest-n1', ':klicktest-a', 'Nord:klicktest-n2', 'Süd:klicktest-s1', ':klicktest-b']);
  await page.keyboard.press('Alt+ArrowDown');
  await expect.poll(order).toEqual([':klicktest-n1', 'Nord:klicktest-n2', ':klicktest-a', 'Süd:klicktest-s1', ':klicktest-b']);
  await expect(row('klicktest-a').locator('.choose')).toBeFocused();

  // F2: Esc and a click elsewhere close the menu; only one is open at a time.
  const summary = (f) => f.locator(':scope > .acts > details.menu > summary');
  const open = () => page.locator('#rules details.menu[open]');
  await summary(folder('Nord')).click();
  await expect(open()).toHaveCount(1);
  await page.keyboard.press('Escape');
  await expect(open()).toHaveCount(0);
  await summary(folder('Nord')).click();
  // The open menu covers the next folder's button: by keyboard.
  await summary(folder('Süd')).focus();
  await page.keyboard.press('Enter');
  await expect(open()).toHaveCount(1);
  await expect(folder('Süd').locator('details.menu')).toHaveAttribute('open', '');
  await page.locator('#rulesTools .rfilter').click();
  await expect(open()).toHaveCount(0);

  // Some rules off: the menu offers both.
  await api.put('/api/admin/rules', { data: { rules: (await listed(api)).map((r) => ({ ...r, enabled: r.pattern !== 'klicktest-n2' })) } });
  await api.post('/api/admin/rules', { data: rule('klicktest-n3', 'Nord') });
  await page.reload();
  await summary(folder('Nord')).click();
  await expect(folder('Nord').getByRole('button', { name: 'Alle einschalten' })).toBeVisible();
  await expect(folder('Nord').getByRole('button', { name: 'Alle ausschalten' })).toBeVisible();
  await page.keyboard.press('Escape');

  // F4: "Move to…" can put it at the start of a folder, and of the top level.
  await row('klicktest-b').locator('.choose').click();
  await row('klicktest-b').getByRole('button', { name: 'Verschieben…' }).click();
  await expect(page.locator('#moveTarget option').first()).toHaveText('Oberste Ebene (ohne Ordner)');
  // The labels match what they do (they were once swapped).
  await expect(page.locator('#moveWhere option[value=start]')).toHaveText('An den Anfang');
  await expect(page.locator('#moveWhere option[value=end]')).toHaveText('Ans Ende');
  await page.locator('#moveWhere').selectOption({ label: 'An den Anfang' });
  await page.locator('.askbox').getByRole('button', { name: 'Verschieben', exact: true }).click();
  await expect.poll(async () => (await order())[0]).toBe(':klicktest-b');
  await row('klicktest-a').locator('.choose').click();
  await row('klicktest-a').getByRole('button', { name: 'Verschieben…' }).click();
  await page.locator('#moveTarget').selectOption('Nord');
  await page.locator('#moveWhere').selectOption('start');
  await page.locator('.askbox').getByRole('button', { name: 'Verschieben', exact: true }).click();
  await expect.poll(order).toEqual([':klicktest-b', ':klicktest-n1', 'Nord:klicktest-a', 'Nord:klicktest-n2', 'Nord:klicktest-n3', 'Süd:klicktest-s1']);
  await sameOrder(page, api);

  // Renaming: a / is refused in the box; onto a folder that exists, it asks first.
  await summary(folder('Süd')).click();
  await folder('Süd').getByRole('button', { name: 'Umbenennen…' }).click();
  await page.locator('#folderName').fill('x/y');
  await page.locator('#folderName').press('Enter');
  await expect(page.locator('.askbox .msg.bad')).toContainText('kein /');
  page.dialogs.length = 0;
  await page.locator('#folderName').fill('nord');
  await page.locator('#folderName').press('Enter');
  await expect.poll(() => page.dialogs[0]).toContain('Den Ordner „nord“ gibt es schon. Beide zusammenlegen? Ihre Regeln stehen danach zusammen an der Stelle des oberen Ordners');
  await expect.poll(order).toEqual([':klicktest-b', ':klicktest-n1', 'Nord:klicktest-a', 'Nord:klicktest-n2', 'Nord:klicktest-n3', 'Nord:klicktest-s1']);
});

test('click test: a long list, dragged across pages; a refusal far down is seen; an empty file', async ({ page, api }) => {
  const many = Array.from({ length: 60 }, (_, n) => rule(`klicktest-${String(n).padStart(2, '0')}`, n >= 58 ? (n === 58 ? 'A' : 'A/S') : ''));
  expect((await (await api.post('/api/admin/rules/import', { data: { file: many, mode: 'replace', apply: true } })).json()).applied).toBeTruthy();
  await signIn(page);
  await page.evaluate(() => localStorage.clear());
  await page.goto('/#rules/monitoring');
  await page.reload();
  const row = (pattern) => page.locator('#rules > .item:not(.folder)').filter({ has: page.locator('code', { hasText: new RegExp('^' + pattern.replace(/[*?]/g, '\\$&') + '$') }) });
  const order = async () => (await listed(api)).map((r) => r.pattern);

  // F4: on page 2, held on the bar above the rows the list turns to page 1, and the rule goes to
  // the top. (The small ‹ took no drop in a real Chrome: the bar is what turns the page.)
  await page.locator('#rules + .pager').getByRole('button', { name: '›' }).click();
  // The rule and the bar both in view, away from the edges of the window (there it scrolls).
  await page.setViewportSize({ width: 1440, height: 1400 });
  const from = row('klicktest-57');
  await page.locator('#rules').evaluate((e) => scrollTo(0, e.getBoundingClientRect().top + scrollY - 200));
  const box = await from.boundingBox();
  await page.mouse.move(box.x + 60, box.y + 12);
  await page.mouse.down();
  // The bars show once dragging: where they are is known only then.
  await page.mouse.move(box.x + 60, box.y + 40, { steps: 3 });
  const back = page.locator('#rules > .dropturn').first();
  await expect(back).toHaveText('‹ Hier halten: vorige Seite');
  const b = await back.boundingBox();
  await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2, { steps: 5 });
  for (let i = 0; i < 8; i++) { await page.waitForTimeout(120); await page.mouse.move(b.x + b.width / 2 + (i % 2), b.y + b.height / 2); }
  await expect(page.locator('#rules + .pager')).toContainText('Seite 1 von 2');
  await page.mouse.wheel(0, -100000);
  await page.waitForTimeout(200);
  const t = await row('klicktest-00').boundingBox();
  await page.mouse.move(t.x + 60, t.y + 12, { steps: 5 });
  await page.mouse.up();
  await expect.poll(async () => (await order())[0]).toBe('klicktest-57');
  await sameOrder(page, api);

  // F6: a folder dropped into its own sub-folder, far down: the refusal is said where it is seen.
  await page.locator('#rules + .pager').getByRole('button', { name: '›' }).click();
  const a = page.locator('#rules > .item.folder[data-folder="A"]');
  const s = page.locator('#rules > .item.folder[data-folder="A/S"]');
  await s.scrollIntoViewIfNeeded();
  page.dialogs.length = 0;
  page.expectRefused();
  await a.dragTo(s, { sourcePosition: { x: 60, y: 12 }, targetPosition: { x: 60, y: 30 } });
  // The list scrolls in itself, so the message line above it is in sight; if it is not, a dialog says it.
  const said = page.locator('#rulesIo > .msg');
  await expect(said).toContainText('nicht in sich selbst');
  await expect(said).toBeInViewport();
  expect(page.dialogs).toEqual([]);
  await page.setViewportSize({ width: 1440, height: 800 });
  await page.evaluate(() => { scrollTo(0, 400); const l = document.querySelector('#rules'); l.scrollTop = l.scrollHeight; });
  await expect(said).not.toBeInViewport();
  page.expectRefused();
  await a.dragTo(s, { sourcePosition: { x: 60, y: 12 }, targetPosition: { x: 60, y: 30 } });
  await expect.poll(() => page.dialogs.join()).toContain('nicht in sich selbst');

  // F5: an empty file in place of all rules empties the list; it can be applied.
  const tools = page.locator('#rulesIo');
  await tools.locator('input[type=file]').setInputFiles({ name: 'leer.json', mimeType: 'application/json', buffer: Buffer.from('{"rules":[]}') });
  const apply = tools.locator('.importbox').getByRole('button', { name: 'Übernehmen' });
  await tools.locator('.importbox select').selectOption('replace');
  await expect(apply).toBeEnabled();
  await expect(tools.locator('.importbox')).toContainText('Nach dem Import ist die Liste leer.');
  await apply.click();
  await expect.poll(async () => (await listed(api)).length).toBe(0);
  // With nothing there (and when updating), an empty file changes nothing, and the box says so.
  await tools.locator('input[type=file]').setInputFiles({ name: 'leer.json', mimeType: 'application/json', buffer: Buffer.from('{"rules":[]}') });
  await expect(tools.locator('.importbox')).toContainText('Die Datei enthält keine Regeln');
  await expect(apply).toBeDisabled();
});
