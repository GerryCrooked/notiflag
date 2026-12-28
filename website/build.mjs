// Builds the notiflag.de pages of the docs (docs/{de,en}/*.md) or the integrations
// (website/integrations/{de,en}/*.md) with the look from theme.mjs. upload.py publishes them.
// `alarm` builds the landing page of the silent alarm (alarm.mjs) as whole pages, for a local preview.
// `site` writes what is pasted by hand: shell/{de,en}.html (legal pages), home/{de,en}/ (Brizy start pages)
// and alarm/{de,en}/ (Brizy pages of the silent alarm, one embed block per file).
// Usage: node build.mjs [docs|int|alarm|site] [out-dir]
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { Marked } from 'marked';
import { flag, SAYS, flagWord, X, styles, header, footer } from './theme.mjs';
import { homeBlocks, homeScript } from './home.mjs';
import { alarmPages } from './alarm.mjs';

const here = path.dirname(fileURLToPath(import.meta.url));
const [coll = 'docs', outDir = path.join(here, 'out')] = process.argv.slice(2);
if (!['docs', 'int', 'alarm', 'site'].includes(coll)) throw new Error('usage: node build.mjs [docs|int|alarm|site] [out-dir]');
if (coll === 'alarm') {
  const built = alarmPages();
  for (const { html, meta } of built) {
    fs.mkdirSync(path.dirname(path.join(outDir, meta.file)), { recursive: true });
    fs.writeFileSync(path.join(outDir, meta.file), html);
  }
  fs.writeFileSync(path.join(outDir, 'manifest-alarm.json'), JSON.stringify(built.map((b) => b.meta), null, 2));
  console.log(`built ${built.length} pages`);
  process.exit(0);
}
// Cuts a built page into Brizy embed blocks: head (styles, header), one per top-level element of <main>, tail.
function embedBlocks(html) {
  const a = html.indexOf('<main'), a2 = html.indexOf('>', a) + 1, b = html.indexOf('</main>');
  const inner = html.slice(a2, b), cuts = [];
  const VOID = new Set(['br', 'img', 'input', 'hr', 'meta', 'link', 'source', 'wbr', 'col', 'area', 'base', 'embed', 'track', 'param']);
  let depth = 0;
  for (const m of inner.matchAll(/<(\/)?([a-zA-Z][\w-]*)\b[^>]*?(\/)?>/g)) {
    if (m[1]) { if (!VOID.has(m[2])) depth--; continue; }
    if (depth === 0) cuts.push(m.index);
    if (!m[3] && !VOID.has(m[2])) depth++;
  }
  if (depth !== 0 || a < 0 || b < 0) throw new Error('embedBlocks: unbalanced markup');
  const secs = cuts.map((c, i) => inner.slice(c, cuts[i + 1] ?? inner.length).trim());
  secs[0] = secs[0].replace(/^<div class="hero"/, '<div class="hero" id="top"');
  return [html.slice(0, a).trim(), ...secs, html.slice(b + 7).trim()];
}
if (coll === 'site') {
  for (const { html, meta } of alarmPages()) {
    const dir = path.join(here, 'alarm', meta.lang);
    fs.rmSync(dir, { recursive: true, force: true });
    fs.mkdirSync(dir, { recursive: true });
    embedBlocks(html).forEach((b, i) => fs.writeFileSync(path.join(dir, `${String(i).padStart(2, '0')}.html`), b + '\n'));
  }
  for (const lang of ['de', 'en']) {
    const o = lang === 'de' ? 'en' : 'de', legal = (l) => X[l].legalLinks[0][0];
    fs.mkdirSync(path.join(here, 'home', lang), { recursive: true });
    fs.mkdirSync(path.join(here, 'shell'), { recursive: true });
    homeBlocks(lang).forEach((b, i) => fs.writeFileSync(path.join(here, 'home', lang, `${i}.html`), b + '\n'));
    fs.writeFileSync(path.join(here, 'shell', `${lang}.html`), `${styles('text')}\n${header(lang, { here: legal(lang), alt: legal(o) })}\n<main class="legal" id="top"><div class="wrap">\n</div></main>\n${footer(lang)}\n`);
  }
  fs.writeFileSync(path.join(here, 'home', 'script.html'), homeScript + '\n');
  console.log('built shell/, home/ and alarm/');
  process.exit(0);
}
const docsDir = coll === 'int' ? path.join(here, 'integrations') : path.join(here, '..', 'docs');
const L = {
  de: { base: '/doku/', home: '/', name: 'Doku', crumbHome: 'Start',
        all: 'Alle Kapitel', prev: 'Zurück', next: 'Weiter', edit: 'Fehler gefunden? Melde ihn auf GitHub',
        toc: 'Auf dieser Seite', search: 'Kapitel suchen', none: 'Kein Kapitel gefunden. Versuch es mit einem kürzeren Begriff.', other: 'en' },
  en: { base: '/en/docs/', home: '/en/', name: 'Docs', crumbHome: 'Home',
        all: 'All chapters', prev: 'Previous', next: 'Next', edit: 'Found a mistake? Report it on GitHub',
        toc: 'On this page', search: 'Search chapters', none: 'No chapter found. Try a shorter term.', other: 'de' },
};

if (coll === 'int') {
  Object.assign(L.de, { base: '/integrationen/', name: 'Integrationen', all: 'Alle Integrationen' });
  Object.assign(L.en, { base: '/en/integrations/', name: 'Integrations', all: 'All integrations' });
}

// GitHub-style anchor, identical to scripts/docs-nav.py
const anchor = (h) => h.replace(/[`*]/g, '').trim().toLowerCase().replace(/[^\p{L}\p{N}_\- ]/gu, '').replace(/ /g, '-');
const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

function frontMatter(text) {
  const m = text.match(/^---\n([\s\S]*?)\n---\n/);
  const data = {};
  for (const line of m[1].split('\n')) { const i = line.indexOf(':'); data[line.slice(0, i).trim()] = line.slice(i + 1).trim(); }
  return [data, text.slice(m[0].length)];
}

// Load all pages
const pages = {};
for (const lang of ['de', 'en']) {
  for (const f of fs.readdirSync(path.join(docsDir, lang)).filter((f) => f.endsWith('.md'))) {
    const [fm, body] = frontMatter(fs.readFileSync(path.join(docsDir, lang, f), 'utf8'));
    fm.order = Number(fm.order);
    fm.file = f;
    fm.url = fm.order === 1 ? L[lang].base : `${L[lang].base}${fm.slug}/`;
    fm.body = body;
    (pages[lang] ??= []).push(fm);
  }
  pages[lang].sort((a, b) => a.order - b.order);
}
const byFile = (lang, f) => pages[lang].find((p) => p.file === f);
const byId = (lang, id) => pages[lang].find((p) => p.id === id);

function renderBody(lang, page) {
  // Drop the outdated "about the name" note at the end of the overview
  let md = page.body.replace(/\n> \*\*(Zum Namen|About the name):\*\*[\s\S]*?(\n\n|$)/, '\n');
  // Drop the leading H1: the page renders its own
  md = md.replace(/^\s*# (.+)\n/, (_, h) => { page.h1 = h.trim(); return ''; });
  const marked = new Marked({ gfm: true });
  marked.use({
    renderer: {
      heading({ tokens, depth, text }) {
        const inner = this.parser.parseInline(tokens);
        return `<h${depth} id="${anchor(text)}">${inner}</h${depth}>\n`;
      },
      link({ href, title, tokens }) {
        const text = this.parser.parseInline(tokens);
        let h = href;
        const m = href.match(/^([a-z0-9-]+\.md)?(#.*)?$/);
        if (m && (m[1] || m[2])) {
          if (m[1]) {
            const t = byFile(lang, m[1]);
            if (!t) throw new Error(`${lang}/${page.file}: broken link ${href}`);
            h = t.url + (m[2] || '');
          } else h = m[2];
        }
        const ext = /^https?:/.test(h) && host(h) !== 'notiflag.de';
        return `<a href="${esc(h)}"${title ? ` title="${esc(title)}"` : ''}${ext ? ' rel="noopener"' : ''}>${text}</a>`;
      },
      table(token) {
        // wrap tables so they scroll on phones
        return `<div class="doc-table">${defaultTable.call(this, token)}</div>\n`;
      },
    },
  });
  return marked.parse(md);
}
// keep a handle on marked's own table renderer
import { Renderer } from 'marked';
const defaultTable = Renderer.prototype.table;


// Docs chapters in groups, by front matter id. A new chapter must be added here.
const GROUPS = [
  { de: 'Einstieg', en: 'Getting started', ids: ['overview', 'quickstart', 'faq'] },
  { de: 'Betrieb', en: 'Operations', ids: ['server', 'configuration', 'client', 'software-deployment', 'license', 'troubleshooting'] },
  { de: 'Meldungen', en: 'Messages', ids: ['messages', 'recipients', 'appearance', 'silent-alarm'] },
  { de: 'Anbinden', en: 'Connecting', ids: ['monitoring', 'rules-import-export', 'active-directory', 'entra-id', 'api'] },
  { de: 'Dienstleister und Sicherheit', en: 'Service providers and security', ids: ['service-provider', 'security'] },
];
if (coll === 'docs') for (const lang of ['de', 'en']) {
  const ids = GROUPS.flatMap((g) => g.ids);
  for (const p of pages[lang]) if (!ids.includes(p.id)) throw new Error(`${lang}/${p.file}: chapter "${p.id}" is in no group (GROUPS in build.mjs)`);
  pages[lang].sort((a, b) => ids.indexOf(a.id) - ids.indexOf(b.id));
}
const host = (u) => { try { return new URL(u).hostname; } catch { return ''; } };
// Removes tags until none are left (one pass would turn "<<b>b>" into "<b>").
const untag = (h) => { let prev; do { prev = h; h = h.replace(/<[^>]*>/g, ''); } while (h !== prev); return h; };
const strip = (h) => untag(h).replace(/&quot;/g, '"').replace(/&#39;/g, "'").replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&amp;/g, '&').trim();
const PRODUCTS = /\b(Zabbix|Checkmk|PRTG|Nagios|Icinga|Grafana|Uptime Kuma|Intune|GPO|Docker|NinjaOne|Datto|Zammad|Terminalserver|terminal server|Webhook|nginx|Caddy|DSGVO|GDPR|SQLite|MSI)\b/gi;
// Words the chapter search finds besides title and description
const keywords = (p) => [...new Set([...p.body.matchAll(/^#+ (.+)$/gm), ...p.body.matchAll(/\*\*([^*]{3,60})\*\*/g), ...p.body.matchAll(PRODUCTS)]
  .flatMap((m) => m[1].toLowerCase().match(/[\p{L}\p{N}-]{3,}/gu) || []))].sort().join(' ');

// Table cells that name a severity look like the bar
const SEV = [['red', 'Störung|Outage'], ['amber', 'Einschränkung|Degraded'], ['blue', 'Hinweis|Notice'], ['green', 'Entwarnung|Behoben|All-clear|All clear|Resolved'], ['violet', 'Stiller Alarm|Silent alarm']];
const chips = (h) => SEV.reduce((s, [c, w]) => s.replace(new RegExp(`<td>(?:<strong>)?(${w})(?:</strong>)?(?: \\((?:rot|gelb|blau|red|yellow|blue)\\))?</td>`, 'g'), `<td><span class="sevc sev-${c}">$1</span></td>`), h);

const DIAG = {
  de: ['Monitoring', 'Ticketsystem, Skript', 'Webhook', 'Admin', 'im Browser', 'Klick', 'Notiflag-Server', 'Docker, eine Datei SQLite. Meldungen, Regeln, Empfänger, Branding, Töne.', 'HTTPS, Long-Poll, etwa eine Sekunde', 'Windows-Client auf jedem Arbeitsplatz', 'Zeigt die Leiste, optional: stiller Alarm.'],
  en: ['Monitoring', 'ticket system, script', 'Webhook', 'Admin', 'in the browser', 'Click', 'Notiflag server', 'Docker, one SQLite file. Messages, rules, recipients, branding, sounds.', 'HTTPS, long poll, about a second', 'Windows client on every workstation', 'Shows the bar, optional: silent alarm.'],
};
const diagram = ([a, b, c, d, e, f, g, h, i, j, k]) => `<div class="diag"><div><p><b>${a}</b>${b}</p><p><b>${d}</b>${e}</p><p class="arr">${c}</p><p class="arr">${f}</p></div><p class="srv"><b>${g}</b>${h}</p><p class="arr">${i}</p><p class="cl"><b>${j}</b>${k}</p></div>`;

function docMain(lang, p, body, list, prev, next) {
  const o = L[lang], cur = (q) => (q === p ? ' aria-current="page"' : '');
  if (p.id === 'overview') body = body.replace(/<pre><code[^>]*>[^<]*┌[\s\S]*?<\/code><\/pre>/, () => diagram(DIAG[lang]));
  const heads = [...body.matchAll(/<h2 id="([^"]+)">([\s\S]*?)<\/h2>/g)];
  const f = ['troubleshooting', 'faq'].includes(p.id) ? 'V' : p.id === 'service-provider' ? 'H' : 'G';
  const side = GROUPS.map((g) => `<div><strong>${g[lang]}</strong>${g.ids.map((id) => byId(lang, id)).map((q) => `<a href="${q.url}"${cur(q)} data-k="${esc(`${q.title} ${q.description} ${keywords(q)}`.toLowerCase())}">${esc(q.title)}</a>`).join('')}</div>`).join('\n');
  return `<main class="legal doc" id="top"><div class="wrap grid-doc">
<aside class="side"><label>${o.search}<input type="search" id="doc-q" autocomplete="off"></label>
<nav aria-label="${o.all}">${side}<p id="doc-none" hidden>${o.none}</p></nav></aside>
<article>
<details class="chap"><summary>${o.all}</summary><nav aria-label="${o.all}">${list.map((q) => `<a href="${q.url}"${cur(q)}>${esc(q.title)}</a>`).join('')}</nav></details>
<header><nav class="crumbs" aria-label="Breadcrumb"><a href="${o.home}">Notiflag</a><span>/</span>${p.order === 1 ? o.name : `<a href="${o.base}">${o.name}</a><span>/</span>${esc(p.title)}`}</nav>
<h1>${esc(p.h1 || p.title)}</h1>
<p class="legal-lead">${esc(p.description)}</p></header>
${body}
<p class="feedback">${flag(f)}<span>${flagWord[lang]} ${f}: ${SAYS[lang][f]} <a href="https://github.com/GerryCrooked/notiflag/issues" rel="noopener">${o.edit}</a></span></p>
<nav class="pager" aria-label="${o.prev} / ${o.next}">${prev ? `<a href="${prev.url}" rel="prev"><small>${o.prev}</small>${esc(prev.title)}</a>` : ''}${next ? `<a href="${next.url}" rel="next"><small>${o.next}</small>${esc(next.title)}</a>` : ''}</nav>
</article>
${heads.length > 1 ? `<aside class="toc"><nav aria-label="${o.toc}"><strong>${o.toc}</strong>${heads.map((h) => `<a href="#${h[1]}">${strip(h[2]).replace(/&/g, '&amp;').replace(/</g, '&lt;')}</a>`).join('')}</nav></aside>` : ''}
</div></main>
<script>(function(){var q=document.getElementById('doc-q');if(!q)return;q.addEventListener('input',function(){var s=q.value.trim().toLowerCase(),n=0;document.querySelectorAll('.side nav > div').forEach(function(d){var v=0;d.querySelectorAll('a').forEach(function(a){var m=!s||a.dataset.k.indexOf(s)>=0;a.hidden=!m;if(m)v++;});d.hidden=!v;n+=v;});document.getElementById('doc-none').hidden=n>0;});})();</script>`;
}

// Raw alarm shown next to the sentence the users see; the sentence is the first quote in the page's introduction
const RAW = { zabbix: 'mail01/SMTP service is down', checkmk: 'intranet01/HTTPS CRIT', prtg: { de: 'Sensor ERP: Down', en: 'Sensor ERP: Down' } };
const INT = { de: { sev: 'Störung', cta: 'In etwa 15 Minuten läuft dein Testserver.', b: 'Zum Schnellstart', tested: 'Getestet' }, en: { sev: 'Outage', cta: 'Your test server is up in about 15 minutes.', b: 'Go to the quick start', tested: 'Tested' } };

function intMain(lang, p, body, list) {
  const o = L[lang], t = INT[lang], index = p.order === 1;
  const [intro, ...parts] = body.split(/(?=<h2 id=")/);
  let right = `<p class="flagcap">${flag('K')}<span>${flagWord[lang]} K: ${SAYS[lang].K}</span></p>`;
  if (!index) {
    const q = strip(intro).match(/[„“"]([^„“”"]+)[“”"]/), raw = RAW[p.id]?.[lang] || RAW[p.id];
    if (!q || !raw) throw new Error(`${lang}/${p.file}: no quoted sentence in the introduction, or no entry in RAW (build.mjs)`);
    right = `<div class="conv"><p class="raw"><span>${esc(p.title)}</span>${esc(raw)}</p><p class="msg"><b>${t.sev}</b><strong>${esc(q[1])}</strong></p></div>`;
  }
  let k = index ? 1 : 0; // the cards of the overview are the first, white section
  const sec = (h) => `<div class="s${k++ % 2 ? ' sea' : ''}"><div class="wrap">${h}</div></div>`;
  const head = (h) => h.replace('<h2 ', '<h2 class="h2" ');
  const out = [];
  if (index) out.push(''); // the introduction goes with the cards
  for (const part of parts) {
    const m = part.match(/^(<h2[\s\S]*?<\/h2>)([\s\S]*)$/), h = head(m[1]); let c = m[2].trim();
    if (/^<p>(?:\0(?: · )?)+\.?<\/p>$/.test(c.replace(/<a [^>]*>[\s\S]*?<\/a>/g, '\0')) || part === parts.at(-1)) continue; // "Get started": the yellow band below
    c = c.replace(/<li>\s*<strong>([\s\S]*?)\.?<\/strong>/g, index && /<ul/.test(c) ? '$&' : '<li><strong class="lt">$1</strong>');
    const rest = (re) => { const r = c.match(re); return [r[0], c.replace(re, '').trim()]; };
    if (/<h3/.test(c)) {
      const qs = c.split(/(?=<h3)/).filter((x) => x.trim());
      out.push(sec(`${h}<div class="cols${qs.length === 4 ? ' q4' : ''}">${qs.map((x) => `<div>${x.trim()}</div>`).join('')}</div>`));
    } else if (/<ol/.test(c)) {
      const [l, r] = rest(/<ol[\s\S]*<\/ol>/);
      out.push(sec(`${h}${l.replace('<ol>', '<ol class="steps">')}${r ? `<div class="more">${r}</div>` : ''}`));
    } else if (index && /<table/.test(c)) {
      const rows = [...c.matchAll(/<tr>\s*<td><a href="([^"]+)">([\s\S]*?)<\/a><\/td>\s*<td>([\s\S]*?)<\/td>\s*<td>([\s\S]*?)<\/td>/g)];
      out[0] = `<div class="s sea2"><div class="wrap"><div class="lede">${intro.trim()}</div><div class="cards">${rows.map((r) => `<a class="card" href="${r[1]}"><span class="big">${r[2]}</span><small>${r[3]}<i>${t.tested}: ${r[4]}</i></small></a>`).join('')}</div></div></div>`;
    } else if (/<ul/.test(c)) {
      const [l, r] = rest(/<ul[\s\S]*<\/ul>/);
      const more = r ? `<div class="more">${r}</div>` : '';
      out.push(sec(index ? `${h}<ul class="rows">${l.slice(4)}${more}` : `${h}<ul class="cols"><li class="plain">${intro.trim()}</li>${l.slice(4)}${more}`));
    } else out.push(sec(`<div class="split">${h}<div>${c}</div></div>`));
  }
  return `<main class="int" id="top">
<div class="int-head"><div class="wrap">
<nav class="crumbs" aria-label="Breadcrumb"><a href="${o.home}">Notiflag</a><span>/</span>${index ? o.name : `<a href="${o.base}">${o.name}</a><span>/</span>${esc(p.title)}`}</nav>
<h1>${esc(p.h1 || p.title)}</h1>
<div class="half"><p class="lede">${esc(p.description)}</p>${right}</div>
</div></div>
${out.join('\n')}
<div class="s yel"><div class="wrap"><div class="half"><h2 class="h2">${t.cta}</h2><div class="btns"><a class="btn btn-primary" href="${X[lang].quick}">${t.b}</a>${index ? '' : `<a class="btn btn-ghost" href="${o.base}">${o.all}</a>`}</div></div></div></div>
</main>`;
}

const manifest = [];
for (const lang of ['de', 'en']) {
  const o = L[lang];
  const list = pages[lang];
  const css = styles('text');
  list.forEach((p, k) => {
    const tr = byId(o.other, p.id);
    const bodyHtml = chips(renderBody(lang, p));
    const faq = [];
    const fm = bodyHtml.match(/<h2 id="(häufige-fragen|faq)">[\s\S]*?(?=<h2 |$)/);
    if (fm) for (const q of fm[0].matchAll(/<h3[^>]*>([\s\S]*?)<\/h3>\s*([\s\S]*?)(?=<h3|<h2|$)/g))
      faq.push({ '@type': 'Question', name: untag(q[1]).trim(), acceptedAnswer: { '@type': 'Answer', text: untag(q[2]).replace(/\s+/g, ' ').trim() } });
    const ld = {
      '@context': 'https://schema.org',
      '@graph': [
        { '@type': coll === 'docs' ? 'TechArticle' : 'WebPage', [coll === 'docs' ? 'headline' : 'name']: p.h1 || p.title, description: p.description, inLanguage: lang,
          url: `https://notiflag.de${p.url}`, about: { '@type': 'SoftwareApplication', name: 'Notiflag' },
          author: { '@type': 'Organization', name: 'IT-Klein', url: 'https://notiflag.de/' },
          publisher: { '@id': 'https://notiflag.de/#organization' } },
        { '@type': 'BreadcrumbList', itemListElement: [
          { '@type': 'ListItem', position: 1, name: 'Notiflag', item: `https://notiflag.de${o.home}` },
          { '@type': 'ListItem', position: 2, name: o.name, item: `https://notiflag.de${o.base}` },
          ...(p.order === 1 ? [] : [{ '@type': 'ListItem', position: 3, name: p.title, item: `https://notiflag.de${p.url}` }]) ] },
        ...(faq.length ? [{ '@type': 'FAQPage', inLanguage: lang, mainEntity: faq }] : []),
      ],
    };
    const main = coll === 'int' ? intMain(lang, p, bodyHtml, list).replace(/<code>[^<\s]{30,}<\/code>/g, (c) => c.slice(0, -7).replace(/\//g, '/<wbr>') + '</code>') : docMain(lang, p, bodyHtml, list, list[k - 1], list[k + 1]);
    const html = `${css}
${header(lang, { here: p.url, alt: tr.url, active: coll === 'int' ? 'int' : 'docs' })}
${main}
<script type="application/ld+json">${JSON.stringify(ld).replace(/</g, '\\u003c')}</script>
${footer(lang)}
`;
    const out = path.join(outDir, coll, lang, `${p.slug}.html`);
    fs.mkdirSync(path.dirname(out), { recursive: true });
    fs.writeFileSync(out, html);
    manifest.push({ lang, id: p.id, slug: p.slug, order: p.order, title: p.title, seo_title: p.seo_title || `${p.title} – Notiflag ${o.name}`, coll, description: p.description, url: p.url, file: `${coll}/${lang}/${p.slug}.html` });
  });
}
fs.writeFileSync(path.join(outDir, `manifest-${coll}.json`), JSON.stringify(manifest, null, 2));
console.log(`built ${manifest.length} pages`);
