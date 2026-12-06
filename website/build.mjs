// Builds the notiflag.de pages of the docs (docs/{de,en}/*.md) or the integrations
// (website/integrations/{de,en}/*.md), wrapped in the self-contained shell of the legal pages
// (website/shell/{de,en}.html: fonts, styles, header, footer). upload.py publishes them.
// Usage: node build.mjs [docs|int] [out-dir]
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { Marked } from 'marked';

const here = path.dirname(fileURLToPath(import.meta.url));
const [coll = 'docs', outDir = path.join(here, 'out')] = process.argv.slice(2);
if (!['docs', 'int'].includes(coll)) throw new Error('usage: node build.mjs [docs|int] [out-dir]');
const docsDir = coll === 'int' ? path.join(here, 'integrations') : path.join(here, '..', 'docs');
const tplDir = path.join(here, 'shell');
const L = {
  de: { tpl: 'de.html', legal: '/impressum/', base: '/doku/', home: '/', name: 'Doku', crumbHome: 'Start',
        all: 'Alle Kapitel', prev: 'Zurück', next: 'Weiter', edit: 'Fehler gefunden? Melde ihn auf GitHub',
        hint: 'Deutsche Version →', other: 'en' },
  en: { tpl: 'en.html', legal: '/en/legal-notice/', base: '/en/docs/', home: '/en/', name: 'Docs', crumbHome: 'Home',
        all: 'All chapters', prev: 'Previous', next: 'Next', edit: 'Found a mistake? Report it on GitHub',
        hint: 'English version →', other: 'de' },
};

const NAV = { de: ['/doku/', 'Doku', '/integrationen/', 'Integrationen'], en: ['/en/docs/', 'Docs', '/en/integrations/', 'Integrations'] };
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
        const ext = /^https?:/.test(h) && !h.startsWith('https://notiflag.de');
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

const DOC_CSS = `<style>
.doc .wrap { max-width: 50rem; }
.doc h1 { font-size: var(--step-3); }
.doc .crumbs { font-size: var(--step--1); color: var(--ink-2); margin-bottom: 1rem; }
.doc .crumbs a { color: inherit; }
.doc h3 { font-size: var(--step-0); font-weight: 700; margin: 1.5rem 0 .4rem; }
.doc ul, .doc ol { margin: 0 0 1rem 1.25rem; padding: 0; max-width: 70ch; }
.doc li { margin: .25rem 0; }
.doc pre { background: var(--code-bg); color: var(--code-fg); padding: 1rem 1.1rem; border-radius: 6px; overflow-x: auto; margin: 0 0 1.1rem; font-size: .85rem; line-height: 1.45; }
.doc pre code { font-size: inherit; background: none; padding: 0; }
.doc :not(pre) > code { background: color-mix(in srgb, var(--ink) 8%, transparent); padding: .1em .3em; border-radius: 3px; }
.doc .doc-table { overflow-x: auto; margin: 0 0 1.25rem; }
.doc table { border-collapse: collapse; width: 100%; font-size: var(--step--1); }
.doc th, .doc td { text-align: left; vertical-align: top; padding: .45rem .6rem; border-bottom: 1px solid var(--rule); }
.doc th { font-weight: 700; }
.doc blockquote { margin: 0 0 1.1rem; padding: .6rem 1rem; border-left: 4px solid var(--flag-blue); background: var(--sheet); }
.doc blockquote p:last-child { margin-bottom: 0; }
.doc .pager { display: flex; justify-content: space-between; gap: 1rem; margin-top: 3rem; padding-top: 1.25rem; border-top: 1px solid var(--rule); }
.doc .pager a { text-decoration: none; font-weight: 600; }
.doc .pager small { display: block; color: var(--ink-2); font-weight: 400; }
.doc .chapters { margin-top: 2.5rem; font-size: var(--step--1); }
.doc .chapters h2 { font-size: var(--step-0); margin-top: 0; }
.doc .chapters ol { columns: 2 14rem; }
.doc .chapters [aria-current] { font-weight: 700; text-decoration: none; }
.doc .feedback { margin-top: 2rem; font-size: var(--step--1); color: var(--ink-2); }
</style>
`;

function shell(lang) {
  const t = fs.readFileSync(path.join(tplDir, L[lang].tpl), 'utf8');
  const i = t.indexOf('<main class="legal"');
  const j = t.indexOf('</main>') + '</main>'.length;
  return [t.slice(0, i), t.slice(j)];
}

const manifest = [];
for (const lang of ['de', 'en']) {
  const [pre0, post] = shell(lang);
  const o = L[lang];
  const list = pages[lang];
  list.forEach((p, k) => {
    const tr = byId(o.other, p.id);
    // header: language switch + hint point at the translation; add docs link to nav
    let pre = pre0.split(L.de.legal).join('\u0000DE').split(L.en.legal).join('\u0000EN');
    pre = pre.replace(/\u0000DE/g, lang === 'de' ? p.url : tr.url).replace(/\u0000EN/g, lang === 'en' ? p.url : tr.url);
    const nv = NAV[lang];
    if (!pre.includes(`href="${nv[0]}"`))
      pre = pre.replace(/(<a href="https:\/\/github\.com\/GerryCrooked\/)[a-z]+"/, `<a href="${nv[2]}">${nv[3]}</a>\n      <a href="${nv[0]}">${nv[1]}</a>\n      $1notiflag"`);
    const bodyHtml = renderBody(lang, p);
    const faq = [];
    const fm = bodyHtml.match(/<h2 id="(häufige-fragen|faq)">[\s\S]*?(?=<h2 |$)/);
    if (fm) for (const q of fm[0].matchAll(/<h3[^>]*>([\s\S]*?)<\/h3>\s*([\s\S]*?)(?=<h3|<h2|$)/g))
      faq.push({ '@type': 'Question', name: q[1].replace(/<[^>]+>/g, '').trim(), acceptedAnswer: { '@type': 'Answer', text: q[2].replace(/<[^>]+>/g, '').replace(/\s+/g, ' ').trim() } });
    const prev = list[k - 1], next = list[k + 1];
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
    const main = `<main class="legal doc" id="top"><div class="wrap">
<nav class="crumbs" aria-label="Breadcrumb"><a href="${o.home}">Notiflag</a> / ${p.order === 1 ? o.name : `<a href="${o.base}">${o.name}</a> / ${esc(p.title)}`}</nav>
<h1>${esc(p.h1 || p.title)}</h1>
<p class="legal-lead">${esc(p.description)}</p>
${bodyHtml}
<nav class="pager" aria-label="${o.prev} / ${o.next}">${prev ? `<a href="${prev.url}" rel="prev"><small>← ${o.prev}</small>${esc(prev.title)}</a>` : '<span></span>'}${next ? `<a href="${next.url}" rel="next" style="text-align:right"><small>${o.next} →</small>${esc(next.title)}</a>` : ''}</nav>
<nav class="chapters" aria-label="${o.all}"><h2>${o.all}</h2><ol>${list.map((q) => `<li><a href="${q.url}"${q === p ? ' aria-current="page"' : ''}>${esc(q.title)}</a></li>`).join('')}</ol></nav>
<p class="feedback"><a href="https://github.com/GerryCrooked/notiflag/issues" rel="noopener">${o.edit}</a></p>
</div></main>
<script type="application/ld+json">${JSON.stringify(ld)}</script>`;
    const html = pre.replace(/<main[\s\S]*$/, '') + DOC_CSS + main + post;
    const out = path.join(outDir, coll, lang, `${p.slug}.html`);
    fs.mkdirSync(path.dirname(out), { recursive: true });
    fs.writeFileSync(out, html);
    manifest.push({ lang, id: p.id, slug: p.slug, order: p.order, title: p.title, seo_title: p.seo_title || `${p.title} – Notiflag ${o.name}`, coll, description: p.description, url: p.url, file: `${coll}/${lang}/${p.slug}.html` });
  });
}
fs.writeFileSync(path.join(outDir, `manifest-${coll}.json`), JSON.stringify(manifest, null, 2));
console.log(`built ${manifest.length} pages`);
