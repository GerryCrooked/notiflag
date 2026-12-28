// Look of notiflag.de: styles, signal flags, header and footer, shared by all pages.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const css = (f) => fs.readFileSync(path.join(here, f), 'utf8').trim();
const R = (x, y, w, h, f) => `<rect x="${x}" y="${y}" width="${w}" height="${h}" fill="var(--flag-${f})"/>`;
const P = (d, f) => `<path d="${d}" fill="var(--flag-${f})"/>`;
const range = (n) => [...Array(n).keys()];
const FLAGS = {
  N: range(16).map((i) => R((i % 4) * 7.5, Math.floor(i / 4) * 5, 7.5, 5, (i + Math.floor(i / 4)) % 2 ? 'white' : 'blue')).join(''),
  O: R(0, 0, 30, 20, 'yellow') + P('M0 0H30V20Z', 'red'),
  T: R(0, 0, 10, 20, 'red') + R(10, 0, 10, 20, 'white') + R(20, 0, 10, 20, 'blue'),
  I: R(0, 0, 30, 20, 'yellow') + '<circle cx="15" cy="10" r="5" fill="var(--flag-black)"/>',
  F: R(0, 0, 30, 20, 'white') + P('M15 0L30 10L15 20L0 10Z', 'red'),
  L: R(0, 0, 15, 10, 'yellow') + R(15, 0, 15, 10, 'black') + R(0, 10, 15, 10, 'black') + R(15, 10, 15, 10, 'yellow'),
  A: R(0, 0, 14, 20, 'white') + P('M14 0H30L23 10L30 20H14Z', 'blue'),
  G: range(6).map((i) => R(i * 5, 0, 5, 20, i % 2 ? 'blue' : 'yellow')).join(''),
  U: R(0, 0, 15, 10, 'red') + R(15, 0, 15, 10, 'white') + R(0, 10, 15, 10, 'white') + R(15, 10, 15, 10, 'red'),
  D: R(0, 0, 30, 5, 'yellow') + R(0, 5, 30, 10, 'blue') + R(0, 15, 30, 5, 'yellow'),
  C: ['blue', 'white', 'red', 'white', 'blue'].map((c, i) => R(0, i * 4, 30, 4, c)).join(''),
  K: R(0, 0, 15, 20, 'yellow') + R(15, 0, 15, 20, 'blue'),
  H: R(0, 0, 15, 20, 'white') + R(15, 0, 15, 20, 'red'),
  P: R(0, 0, 30, 20, 'blue') + R(10, 6.7, 10, 6.6, 'white'),
  V: R(0, 0, 30, 20, 'white') + P('M0 0H5L15 7.2L25 0H30V2.5L19.5 10L30 17.5V20H25L15 12.8L5 20H0V17.5L10.5 10L0 2.5Z', 'red'),
};
export const flag = (c) => `<svg viewBox="0 0 30 20" aria-hidden="true">${FLAGS[c]}</svg>`;
// Meanings in the International Code of Signals
export const SAYS = {
  de: { U: '„Sie begeben sich in Gefahr.“', D: '„Halten Sie sich frei von mir.“', C: '„Ja.“', G: '„Ich brauche einen Lotsen.“', V: '„Ich brauche Hilfe.“', H: '„Ich habe einen Lotsen an Bord.“', K: '„Ich möchte mit Ihnen in Verbindung treten.“', P: '„Alle an Bord, das Schiff läuft aus.“' },
  en: { U: '“You are running into danger.”', D: '“Keep clear of me.”', C: '“Yes.”', G: '“I require a pilot.”', V: '“I require assistance.”', H: '“I have a pilot on board.”', K: '“I wish to communicate with you.”', P: '“All aboard, we are about to sail.”' },
};
export const flagWord = { de: 'Flagge', en: 'Flag' };
export const GH = 'https://github.com/GerryCrooked/notiflag';
export const X = {
  de: { home: '/', docs: '/doku/', int: '/integrationen/', alarm: '/stiller-alarm/', quick: '/doku/schnellstart/', faq: '/doku/faq/', hint: ['/en/', 'en', 'English version →', 'Schließen'], nav: 'Seitenbereiche', lang: 'Sprache', menu: 'Menü', go: 'Kostenlos starten',
    links: ['So geht’s', 'Integrationen', 'Stiller Alarm', 'Für Dienstleister', 'Preise', 'Doku'], hoist: 'NOTIFLAG in Signalflaggen', abc: ['https://de.wikipedia.org/wiki/Flaggenalphabet', 'Was bedeuten die Flaggen? Das Flaggenalphabet bei Wikipedia'], by: 'Notiflag von IT-Klein',
    product: 'Produkt', docsT: 'Doku', quickT: 'Schnellstart', all: 'Alle Kapitel', faqT: 'Häufige Fragen', legal: 'Rechtliches',
    legalLinks: [['/impressum/', 'Impressum'], ['/datenschutz/', 'Datenschutz'], ['/agb/', 'AGB']] },
  en: { home: '/en/', docs: '/en/docs/', int: '/en/integrations/', alarm: '/en/silent-alarm/', quick: '/en/docs/quickstart/', faq: '/en/docs/faq/', hint: ['/', 'de', 'Deutsche Version →', 'Close'], nav: 'Sections', lang: 'Language', menu: 'Menu', go: 'Start for free',
    links: ['How it works', 'Integrations', 'Silent alarm', 'For MSPs', 'Pricing', 'Docs'], hoist: 'NOTIFLAG in signal flags', abc: ['https://en.wikipedia.org/wiki/International_maritime_signal_flags', 'What do the flags mean? Maritime signal flags on Wikipedia'], by: 'Notiflag by IT-Klein',
    product: 'Product', docsT: 'Docs', quickT: 'Quick start', all: 'All chapters', faqT: 'FAQ', legal: 'Legal',
    legalLinks: [['/en/legal-notice/', 'Legal notice'], ['/en/privacy/', 'Privacy'], ['/en/terms/', 'Terms']] },
};
const links = (lang, onHome) => { const x = X[lang], h = onHome ? '' : x.home;
  return [[h + '#so', 'so'], [x.int, 'int'], [x.alarm, 'alarm'], [h + '#msp', 'msp'], [h + '#preise', 'preise'], [x.docs, 'docs']].map(([u, k], i) => [u, x.links[i], k]); };

export const styles = (...extra) => `<link rel="preload" href="/wp-content/uploads/2026/11/archivo-var-latin.woff2" as="font" type="font/woff2" crossorigin>
<style>
${[css('theme.css'), ...extra.map((e) => css(`theme-${e}.css`))].join('\n')}
</style>`;

// alt: URL of this page in the other language; here: this page's own URL
export function header(lang, { here: url, alt, active = '', bar = '' }) {
  const x = X[lang], o = lang === 'de' ? 'en' : 'de', home = url === x.home;
  const a = links(lang, home).map(([u, t, k]) => `<a href="${u}"${k === active ? ' aria-current="true"' : ''}>${t}</a>`).join('\n      ');
  const sw = `<div class="lang" role="group" aria-label="${x.lang}">${['de', 'en'].map((l) => `<a href="${l === lang ? url : alt}" hreflang="${l}" lang="${l}"${l === lang ? ' aria-current="true"' : ''}>${l.toUpperCase()}</a>`).join('')}</div>`;
  const go = `<a class="go" href="${x.quick}">${x.go}</a>`;
  return `<div class="lang-hint" id="lang-hint" hidden=""><div class="wrap"><a href="${alt}" hreflang="${o}" lang="${o}">${x.hint[2]}</a><button type="button" aria-label="${x.hint[3]}">×</button></div></div>
<div class="site-top">
${bar}<header class="nav">
  <div class="wrap">
    <a class="brand" href="${home ? '#top' : x.home}">${flag('N')}Notiflag</a>
    <nav class="nav-links" aria-label="${x.nav}">
      ${a}
    </nav>
    ${sw}
    ${go}
    <details class="menu"><summary>${x.menu}</summary><nav aria-label="${x.menu}">
      ${a}
      <div>${go}${sw}</div>
    </nav></details>
  </div>
</header>
</div>
<script>
(function () {
  var page = (document.documentElement.lang || 'de').slice(0, 2).toLowerCase();
  var prefs = (navigator.languages && navigator.languages.length) ? navigator.languages : [navigator.language || ''];
  var wantsDe = String(prefs[0] || '').slice(0, 2).toLowerCase() === 'de';
  var hint = document.getElementById('lang-hint');
  var key = 'nf-lang-hint';
  document.querySelectorAll('.menu a').forEach(function (a) { a.addEventListener('click', function () { a.closest('details').open = false; }); });
  try { if (localStorage.getItem(key)) return; } catch (e) {}
  if (!hint || (page === 'de') === wantsDe) return;
  hint.hidden = false;
  hint.querySelector('button').addEventListener('click', function () {
    hint.hidden = true; try { localStorage.setItem(key, '1'); } catch (e) {}
  });
})();
</script>`;
}

export function footer(lang, onHome = false) {
  const x = X[lang], l = links(lang, onHome), a = (u, t) => `<a href="${u}"${u.startsWith('http') ? ' rel="noopener"' : ''}>${t}</a>`;
  const col = (t, ls) => `<nav aria-label="${t}"><strong>${t}</strong>${ls.map(([u, n]) => a(u, n)).join('')}</nav>`;
  return `<footer class="nf-foot">
  <div class="wrap"><div class="hoist" role="img" aria-label="${x.hoist}">${[...'NOTIFLAG'].map((c) => `<figure>${flag(c)}<figcaption>${c}</figcaption></figure>`).join('')}</div>
  <p class="hoist-link"><a href="${x.abc[0]}" rel="noopener">${x.abc[1]}</a></p>
  <div class="foot-cols">
    <div><strong>${x.by}</strong>${a('mailto:vertrieb@notiflag.de', 'vertrieb@notiflag.de')}</div>
    ${col(x.product, l.slice(0, 5))}
    ${col(x.docsT, [[x.quick, x.quickT], [x.docs, x.all], [x.faq, x.faqT], [GH, 'GitHub']])}
    ${col(x.legal, x.legalLinks)}
  </div></div>
</footer>`;
}
