// Shared by all UI tests: signing in, the admin API, and the checks every page must pass:
// no browser errors, no visible null/undefined/{placeholder}, no English in the German UI.
const base = require('@playwright/test');
const { expect } = base;

// English words allowed in the German UI: names, and words German uses as they are.
const ENGLISH_ALLOWED = new Set([
  'notiflag', 'microsoft', 'entra', 'windows', 'webhook', 'webhooks', 'monitoring', 'json', 'api', 'host',
  'hub', 'tag', 'teams', 'rdp', 'mst', 'msi', 'license_key', 'altgr', 'win', 'alt', 'ctrl', 'shift', 'github',
  'escape', 'docker', 'smtp', 'url', 'id', 'ids', 'push', 'online', 'offline', 'test',
  'english', // its own name in the list of languages
]);

// Words of the English texts that German never uses: their appearance means an untranslated text.
let englishOnly = null;
// Texts as written in the language files: an input may show one as its placeholder, such as the
// standard title "Stiller Alarm von {user} an {computer}" that is filled in when sending.
let templates = new Set();
async function englishWords(request) {
  if (englishOnly) return englishOnly;
  const words = (texts) => {
    const out = new Set();
    for (const [key, v] of Object.entries(texts)) {
      if (key === '_meta') continue;
      for (const form of typeof v === 'string' ? [v] : Object.values(v)) {
        for (const w of form.replace(/\{\w+\}/g, ' ').match(/[A-Za-zÄÖÜäöüß]{3,}/g) || []) out.add(w.toLowerCase());
      }
    }
    return out;
  };
  const en = words(await (await request.get('/api/locales/en')).json());
  const deTexts = await (await request.get('/api/locales/de')).json();
  const de = words(deTexts);
  // Standard texts of every language: the language tests show them as placeholders as well.
  for (const code of ['de', 'en', 'es', 'fr', 'it', 'ja', 'ko', 'nl', 'pl', 'pt-br', 'tr', 'zh-hans']) {
    const texts = code === 'de' ? deTexts : await (await request.get('/api/locales/' + code)).json();
    for (const [key, v] of Object.entries(texts)) if (key !== '_meta') for (const f of typeof v === 'string' ? [v] : Object.values(v)) templates.add(f);
  }
  englishOnly = new Set([...en].filter((w) => !de.has(w) && !ENGLISH_ALLOWED.has(w)));
  return englishOnly;
}

// Everything a user sees on the page: visible text, and labels, titles and placeholders of
// visible elements. Static texts of index.html (data-i18n) may explain placeholders such as {host}.
async function visibleTexts(page) {
  return page.evaluate(() => {
    const out = [];
    const shown = (el) => el && el.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true });
    const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    for (let n = walker.nextNode(); n; n = walker.nextNode()) {
      const el = n.parentElement, text = n.textContent.trim();
      if (!text || !shown(el) || el.closest('script,style,code,pre,textarea')) continue;
      // data-template: a text an admin wrote with placeholders, such as the title of a rule.
      out.push({ text, staticText: !!el.closest('[data-i18n],[data-template]'), where: el.tagName.toLowerCase() + (el.id ? '#' + el.id : '') });
    }
    for (const el of document.querySelectorAll('[placeholder],[aria-label],[title]')) {
      if (!shown(el)) continue;
      for (const attr of ['placeholder', 'aria-label', 'title']) {
        const v = el.getAttribute(attr);
        if (v) out.push({ text: v, staticText: false, where: `${el.tagName.toLowerCase()}[${attr}]` });
      }
    }
    for (const sel of document.querySelectorAll('select')) {
      if (shown(sel)) for (const o of sel.options) if (o.translate) out.push({ text: o.textContent.trim(), staticText: false, where: 'option' });
    }
    return out;
  });
}

// Data the tests themselves enter (rule names, keywords, patterns) is not UI text.
const TEST_DATA = /^(klicktest|kaputt|kasse|empfang|edv|standort|kritis|mail|vpn|homeoffice|import-|pc-|host:|team:|\*|e-mail ist|vpn fällt|other$)/i; // other: a user of messages.spec.js

// english: false for other languages than German (they are checked by scripts/i18n-check.py and review).
async function checkPage(page, request, step, { english: checkEnglish = true } = {}) {
  const words = await englishWords(request); // fills the standard texts as well
  const english = checkEnglish ? words : new Set();
  const problems = [];
  for (const { text, staticText, where } of await visibleTexts(page)) {
    if (/\b(null|undefined|NaN)\b/.test(text)) problems.push(`${where}: "${text}" shows null/undefined`);
    const template = where.endsWith('[placeholder]') && templates.has(text);
    if (!staticText && !template && /\{[a-z_]+\}/.test(text)) problems.push(`${where}: "${text}" has an unfilled placeholder`);
    if (TEST_DATA.test(text)) continue;
    const found = (text.replace(/\{\w+\}|[\w.-]+\.json|[\w.-]+\.local\b|\blocal:/g, " ").match(/[A-Za-zÄÖÜäöüß]{3,}/g) || []).filter((w) => english.has(w.toLowerCase()));
    if (found.length) problems.push(`${where}: "${text}" looks English (${found.join(', ')})`);
  }
  expect(problems, `UI texts after "${step}"`).toEqual([]);
}

const test = base.test.extend({
  // Every test: browser errors fail it, and confirm() dialogs are recorded and answered with yes.
  // A request the server refuses on purpose (a check the test provokes) is logged by the browser
  // as well: the test announces it with page.expectRefused(), any other one fails the test.
  page: async ({ page }, use) => {
    const errors = [];
    let refused = 0;
    page.expectRefused = () => { refused += 1; };
    page.on('pageerror', (e) => errors.push('exception: ' + e.message));
    page.on('console', (m) => {
      if (m.type() !== 'error' && m.type() !== 'warning') return;
      if (/Failed to load resource: .* status of 4\d\d/.test(m.text()) && refused > 0) { refused -= 1; return; }
      errors.push(`console.${m.type()}: ${m.text()}`);
    });
    page.dialogs = [];
    page.on('dialog', async (d) => { page.dialogs.push(d.message()); await d.accept(); });
    await use(page);
    expect(errors, 'browser console').toEqual([]);
  },
  // The admin API, for starting each test from empty rule lists.
  api: async ({ playwright }, use) => {
    const api = await playwright.request.newContext({
      baseURL: process.env.UI_TEST_BASE,
      extraHTTPHeaders: { Authorization: 'Bearer ' + process.env.UI_TEST_ADMIN },
    });
    for (const base of ['/api/admin/alarm/rules', '/api/admin/rules']) {
      const res = await api.put(base, { data: { rules: [] } });
      expect(res.ok(), await res.text()).toBeTruthy();
    }
    await use(api);
    await api.dispose();
  },
});

async function signIn(page) {
  await page.goto('/');
  await page.locator('#pass').fill(process.env.UI_TEST_ADMIN);
  await page.locator('#loginForm').evaluate((f) => f.requestSubmit());
  await expect(page.locator('#side')).toBeVisible();
}

module.exports = { test, expect, signIn, checkPage };
