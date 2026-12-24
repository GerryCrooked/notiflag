// The rule pages in every built-in language (A3): nothing cut off, nothing overlapping, no
// null/undefined or unfilled placeholders. Each page is attached as a screenshot to the report.
const path = require('path');
const { test, expect, signIn, checkPage } = require('./fixtures');

const LANGS = ['de', 'en', 'es', 'fr', 'it', 'ja', 'ko', 'nl', 'pl', 'pt-br', 'tr', 'zh-hans'];

// Text that does not fit its box, and controls of one row that cover each other.
async function layoutProblems(page) {
  return page.evaluate(() => {
    const out = [];
    const shown = (el) => el.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true });
    const name = (el) => `${el.tagName.toLowerCase()}${el.id ? '#' + el.id : ''} "${(el.innerText || el.value || '').trim().slice(0, 40)}"`;
    for (const el of document.querySelectorAll('main button, main .chip, main label, main h2, main h3, main th, main select, #nav button, .subtabs button, .topics button')) {
      if (!shown(el)) continue;
      const style = getComputedStyle(el);
      const clips = style.overflow !== 'visible' || style.textOverflow === 'ellipsis' || el.tagName === 'SELECT' || el.tagName === 'BUTTON';
      if (clips && el.scrollWidth > el.clientWidth + 2) out.push(`cut off: ${name(el)} (${el.scrollWidth} > ${el.clientWidth})`);
    }
    for (const row of document.querySelectorAll('main .rtools, main .acts, main .row, main .ibtools, main .set, .setbar, .topics, .checkrow, #nav, .subtabs')) {
      if (!shown(row)) continue;
      const kids = [...row.children].filter(shown).map((el) => [el, el.getBoundingClientRect()]);
      for (let i = 0; i < kids.length; i++) {
        for (let j = i + 1; j < kids.length; j++) {
          const [a, ra] = kids[i], [b, rb] = kids[j];
          const w = Math.min(ra.right, rb.right) - Math.max(ra.left, rb.left);
          const h = Math.min(ra.bottom, rb.bottom) - Math.max(ra.top, rb.top);
          if (w > 2 && h > 2) out.push(`overlap: ${name(a)} and ${name(b)}`);
        }
      }
    }
    return out;
  });
}

test.describe('rule pages in every language', () => {
  test.beforeEach(async ({ api }) => {
    // Rules with long names and several keywords, so the lists show what wraps.
    for (const rule of [
      { name: 'Empfang Erdgeschoss Hauptgebäude', enabled: true, sources: ['host:PC-EMPFANG-01'], targets: ['team:EDV'], tags: ['standort-nord', 'kritis', 'import-2026-12-15'] },
      { name: 'Kasse', enabled: false, sources: ['team:Empfang'], targets: [], fallback: 'off', tags: ['kasse'] },
      // Behind the first rule: it shows the warning that it never applies (A6).
      { name: 'Empfang Erdgeschoss Hauptgebäude Kopie', enabled: true, sources: ['host:PC-EMPFANG-01'], targets: ['team:EDV'] },
    ]) expect((await api.post('/api/admin/alarm/rules', { data: rule })).ok()).toBeTruthy();
    for (const rule of [
      { pattern: 'mail*/*', title: 'E-Mail ist gestört', message: 'Senden und Empfangen kann ausfallen.', severity: 'error', tags: ['mail'] },
      { pattern: '*vpn*', title: 'VPN fällt aus', severity: 'warning', targets: ['team:Empfang'], tags: ['vpn', 'homeoffice'] },
      { pattern: 'mail01.example.local/*', title: 'Mailserver 1', severity: 'error' },
    ]) expect((await api.post('/api/admin/rules', { data: rule })).ok()).toBeTruthy();
    // The inbound log (B1) with an entry of each kind of step: a rule with waiting time, no rule
    // and dropped, refused for its token.
    for (const g of (await (await api.get('/api/admin/integrations')).json()).integrations) await api.delete('/api/admin/integrations/' + g.id);
    expect((await api.delete('/api/admin/inbound')).ok()).toBeTruthy();
    const made = await (await api.post('/api/admin/integrations', { data: { name: 'Klicktest Zabbix', unmatched: 'ignore', delay_seconds: 60 } })).json();
    for (const data of [{ status: 'CRIT', host: 'mail02', service: 'SMTP', title: 'SMTP' }, { status: 'DOWN', host: 'klicktest-drucker3', title: 'Toner' }]) {
      expect((await api.post('/api/hooks/' + made.token, { data })).ok()).toBeTruthy();
    }
    await api.post('/api/hooks/wrong-token-0123456789abcdefghijkl', { data: {} });
    // A rule deleted again, so each list has an earlier state to show.
    for (const [base, rule] of [['/api/admin/alarm/rules', { name: 'Weg', sources: ['host:X'] }], ['/api/admin/rules', { pattern: 'weg', title: 'Weg' }]]) {
      const { id } = await (await api.post(base, { data: rule })).json();
      expect((await api.delete(`${base}/${id}`)).ok()).toBeTruthy();
    }
  });

  test.afterEach(async ({ api }) => {
    // The rule of the inbound log opened a message: it would show up in other tests.
    for (const i of (await (await api.get('/api/admin/incidents')).json()).incidents) await api.delete('/api/admin/incidents/' + i.id);
    const settings = await (await api.get('/api/admin/settings')).json();
    await api.put('/api/admin/settings', { data: { ...settings, language: 'de' } });
  });

  for (const lang of LANGS) {
    test(lang, async ({ page, api, request }, testInfo) => {
      const settings = await (await api.get('/api/admin/settings')).json();
      expect((await api.put('/api/admin/settings', { data: { ...settings, language: lang } })).ok()).toBeTruthy();
      await signIn(page);
      const problems = [];
      for (const sub of ['alarm', 'monitoring']) {
        await page.goto(`/#rules/${sub}`);
        await page.reload();
        const tools = page.locator(sub === 'alarm' ? '#alarmIo' : '#rulesIo');
        await expect(page.locator(sub === 'alarm' ? '#alarmRules .item' : '#rules .item')).toHaveCount(3);
        await expect(page.locator(sub === 'alarm' ? '#alarmRules .never' : '#rules .never')).toHaveCount(1);
        // The import preview with problems shows the longest texts of the page.
        if (sub === 'alarm') {
          // The last row with a step and fallback recipients, and the answers of the check.
          await page.locator('#alarmRest').click();
          await page.locator('#sAlarmStepAdd').click();
          await page.locator('#sAlarmFallback').selectOption('targets');
          await page.locator('#sAlarmTexts summary').click();
          await page.locator('#arComputer').fill('PC-A');
          await page.locator('#arCheck').click();
          await expect(page.locator('#arWhich')).not.toBeEmpty();
          problems.push(...(await layoutProblems(page)).map((p) => `for everyone else: ${p}`));
          await page.locator('#arCancel').click();
          await page.locator('#alarmRules .choose').nth(1).click();
        }
        if (sub === 'monitoring') {
          // A rule chosen, then what a filter offers for all rules shown.
          await page.locator('#rules .choose').nth(1).click();
          problems.push(...(await layoutProblems(page)).map((p) => `rule open: ${p}`));
          await page.locator('#rulesTools .rfilter').fill('mail');
          problems.push(...(await layoutProblems(page)).map((p) => `rules filtered: ${p}`));
          await page.locator('#rulesTools .rfilter').fill('');
        }
        await tools.locator('input[type=file]').setInputFiles(path.join(__dirname, 'files', sub === 'alarm' ? 'kaputt.json' : 'monitoring.json'));
        await expect(tools.locator('.importbox [role=status]')).not.toBeEmpty();
        // And the earlier states of the list (A5), with their longest texts.
        await tools.locator('button[aria-expanded]').click();
        await expect(tools.locator('.histbox .snapshots li').first()).toBeVisible();
        if (sub === 'monitoring') {
          // The inbound log has its own page: every entry opened, steps of the decision and received data.
          await page.goto('/#monitoring');
          // The form with an address just made, and the connection of a source.
          await page.locator('#sourceNew').click();
          await page.locator('#gName').fill('Klicktest Sprachen');
          await page.locator('#gSave').click();
          await expect(page.locator('#tokenBox')).toBeVisible();
          await checkPage(page, request, `${lang} source`, { english: lang === 'de' });
          problems.push(...(await layoutProblems(page)).map((p) => `source: ${p}`));
          await page.locator('#gDelete').click();
          await expect(page.locator('#sourceBox')).toBeHidden();
          const entries = page.locator('#inbound .iblist .entry');
          await expect(entries).toHaveCount(3);
          for (const d of await entries.all()) await d.locator('.toggle').click();
          await expect(page.locator('#inbound .iblist pre')).toHaveCount(3);
          await checkPage(page, request, `${lang} inbound log`, { english: lang === 'de' });
          problems.push(...(await layoutProblems(page)).map((p) => `inbound log: ${p}`));
          // "Which rule applies?" (B3) with the longest result: a rule, recipients, bar, waiting time, steps.
          await page.locator('#inbound .entry.rule + .detail [data-act=check]').click();
          await expect(page.locator('#mcResult ol li')).not.toHaveCount(0);
          // "Make a rule from it" (B2): the proposal with its four ways and the trial.
          await page.goto('/#monitoring');
          await page.locator('#inbound .entry.rule + .detail [data-act=rule-from]').click();
          await expect(page.locator('#rChoices input')).toHaveCount(4);
          await expect(page.locator('#rTrial')).not.toBeEmpty();
        }
        await checkPage(page, request, `${lang} ${sub}`, { english: lang === 'de' });
        problems.push(...(await layoutProblems(page)).map((p) => `${sub}: ${p}`));
        const shot = testInfo.outputPath(`${lang}-${sub}.png`);
        await page.screenshot({ path: shot, fullPage: true });
        await testInfo.attach(`${lang}-${sub}.png`, { path: shot, contentType: 'image/png' });
      }
      // The other pages: menu, tabs, headings and buttons fit as well.
      for (const at of ['incidents', 'incidents/new', 'deploy/overview', 'deploy/groups', 'deploy/install', 'settings/look', 'settings/bar', 'settings/offline', 'settings/alarm', 'settings/links', 'settings/backup']) {
        await page.goto('/#' + at);
        await expect(page.locator('#tab-' + at.split('/')[0])).toBeVisible();
        if (at.startsWith('settings/')) {
          // With everything rarely needed, and the bar with its longest text.
          for (const d of await page.locator('.setpage:visible .rare').all()) await d.evaluate((el) => { el.open = true; });
          if (at === 'settings/look') await page.locator('#sName').fill('');
          if (at === 'settings/look') await page.locator('#setSave').click();
          await checkPage(page, request, `${lang} ${at}`, { english: lang === 'de' && at !== 'settings/bar' });
        }
        problems.push(...(await layoutProblems(page)).map((p) => `${at}: ${p}`));
        if (at === 'settings/look') await page.locator('#setDiscard').click();
      }
      // "Sign out" on one line and inside the side bar (click test rc.2: Japanese broke it inside the word).
      const out = await page.locator('#logout').evaluate((el) => {
        const text = document.createRange(); text.selectNodeContents(el); // the button itself is 40 px high
        const r = text.getBoundingClientRect(), side = el.closest('#side').getBoundingClientRect();
        return { oneLine: r.height < parseFloat(getComputedStyle(el).fontSize) * 1.8, inside: r.right <= side.right + 1 };
      });
      expect(out, `sign out in ${lang}`).toEqual({ oneLine: true, inside: true });
      // Nachtest B7: in a narrow window as well.
      const size = page.viewportSize();
      await page.setViewportSize({ width: 820, height: size.height });
      const narrow = await page.locator('#logout').evaluate((el) => { const text = document.createRange(); text.selectNodeContents(el); return text.getBoundingClientRect().height < parseFloat(getComputedStyle(el).fontSize) * 1.8; });
      await page.setViewportSize(size);
      expect(narrow, `sign out in a narrow window in ${lang}`).toBe(true);
      expect(problems, `layout in ${lang}`).toEqual([]);
    });
  }
});
