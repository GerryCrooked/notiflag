'use strict';
// Admin UI. No framework, no build step. All server text is inserted as text nodes.

const $ = (id) => document.getElementById(id);
let strings = {};
// English text of every server error -> its key, to show errors in the UI language.
let errorKeys = {};
let meta = {};
let settings = {};
let directory = { directory: false, groups: [], ous: [], users: [] };
let timer = null;
// The pages of the menu, some split into sub-pages. The address names both: #rules/alarm.
const PAGES = { incidents: ['home', 'new'], monitoring: [], rules: ['monitoring', 'alarm'], deploy: ['overview', 'groups', 'install'],
  settings: ['look', 'bar', 'offline', 'alarm', 'links', 'backup'] };
const TABS = Object.keys(PAGES);
// Addresses from before 0.14 whose content moved.
const MOVED = { 'settings/monitoring': 'monitoring', 'settings/groups': 'deploy/groups', 'settings/general': 'settings/look', 'settings/sounds': 'settings/bar' };
// The page on screen, and the sub-page last seen of every page.
const here = { tab: '', sub: '', address: () => '#' + here.tab + (here.sub && here.sub !== 'home' ? '/' + here.sub : '') };
const lastSub = {};
// Add-on hooks (see Notiflag.extend at the end of this file).
const ext = { kinds: [], meta: [], loaders: {} };
const extKind = (k) => ext.kinds.find((x) => x.kind === k);

// A text, or with `count` the plural form the language needs for it (see i18n.rs).
const pluralRules = {};
const t = (key, fallback, count) => {
  const v = strings[key];
  if (!v || typeof v !== 'object') return v || fallback || key;
  let form = 'other';
  if (count !== undefined) {
    try {
      const lang = meta.language || 'en';
      form = (pluralRules[lang] ||= new Intl.PluralRules(lang)).select(Number(count));
    } catch { /* unknown language: other */ }
  }
  return v[form] || v.other || fallback || key;
};

function h(tag, attrs, ...children) {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs || {})) {
    if (k === 'class') el.className = v;
    else if (k.startsWith('on')) el.addEventListener(k.slice(2), v);
    else if (v !== false && v != null) el.setAttribute(k, v);
  }
  for (const c of children.flat()) if (c != null && c !== false) el.append(c);
  return el;
}

// The server answers in English; known texts are shown in the UI language.
// Known as a whole, or as the start of "<text>: <details>".
function translateError(text) {
  const head = errorKeys[text] ? text : text.split(': ')[0];
  return errorKeys[head] ? t(errorKeys[head], head) + text.slice(head.length) : text;
}

async function api(method, path, body) {
  const opts = { method, credentials: 'same-origin', headers: {} };
  if (body instanceof Blob) opts.body = body;
  else if (body !== undefined) { opts.headers['Content-Type'] = 'application/json'; opts.body = JSON.stringify(body); }
  let res, text;
  try { res = await fetch(path, opts); text = await res.text(); } catch { res = null; }
  // No answer at all, or the proxy in front says that the server is gone.
  if (!res || [502, 503, 504].includes(res.status)) {
    answering(false);
    throw new Error(t('server_gone', 'The server is not answering.'));
  }
  answering(true);
  if (!res.ok) {
    const e = new Error(translateError(text) || res.statusText); e.status = res.status; throw e;
  }
  try { return JSON.parse(text); } catch { return text; }
}

// The server stopped answering: said at the top of every page, with the time of the last answer.
// What is on screen stays, and so do entries. Once it answers again, the page is brought up to date.
let lastAnswer = null, gone = false;
function answering(yes) {
  if (yes) lastAnswer = Date.now() / 1000;
  if (gone === !yes) return;
  gone = !yes;
  $('serverGone').textContent = gone ? t('server_gone', 'The server is not answering.')
    + (lastAnswer ? ' ' + fill(t('server_gone_since', 'You see the state of {time}.'), { time: when(lastAnswer) }) : '') : '';
  $('serverGone').hidden = !gone;
  if (!gone && !$('side').hidden) loadPage();
}

function say(id, text, good) {
  const el = typeof id === 'string' ? $(id) : id;
  el.textContent = text || '';
  el.className = 'msg ' + (good ? 'good' : 'bad');
}

const when = (ts) => new Date(ts * 1000).toLocaleString(meta.language || undefined, { dateStyle: 'short', timeStyle: 'short' });

// ---- recipients picker -------------------------------------------------------

// With add-on recipient kinds (the hub), "no recipients" means this server's own desktops only. There it
// has to be chosen in the forms that send messages: LOCAL stands for it in a picker and is never sent.
const everyone = () => (ext.kinds.length ? t('everyone_here', 'Only computers directly on this hub') : t('everyone', 'Everyone'));
const LOCAL = 'local:';

// Who did something: a user name, "api", "monitoring:<name>", "hub:<name>", "schedule".
function actorLabel(a) {
  if (!a) return null;
  if (a === 'api') return t('actor_api', 'API');
  if (a === 'schedule') return t('actor_schedule', 'schedule');
  if (a.startsWith('monitoring:')) return a.slice(11) + ' (' + t('actor_monitoring', 'monitoring') + ')';
  if (a.startsWith('hub:')) return a.slice(4) + ' (' + t('actor_hub', 'service provider') + ')';
  if (a.startsWith('alarm:')) return a.slice(6) + ' (' + t('actor_alarm', 'silent alarm') + ')';
  return a;
}

function targetLabel(target) {
  const i = target.indexOf(':');
  const kind = target.slice(0, i), value = target.slice(i + 1);
  if (target === LOCAL || (target === 'host:*' && ext.kinds.length)) return everyone();
  if (extKind(kind) && extKind(kind).labelFor) return extKind(kind).labelFor(value);
  if (kind === 'host') {
    return /[*?]/.test(value) ? t('kind_host_pattern', 'Computer pattern') + ': ' + value : t('kind_computer', 'Computer') + ': ' + value.toUpperCase();
  }
  const short = kind === 'group' || kind === 'ou' ? value.split(',')[0].replace(/^(cn|ou)=/i, '')
    : isEntra(kind) ? entraName(target) || value : value;
  return t('kind_' + kind.replace('-', '_'), kind) + ': ' + short;
}

// Entra ID recipients are stored by object ID. Names come from /api/admin/targets for recipients in
// use, and from the search for those just picked.
const isEntra = (kind) => kind === 'entra-group' || kind === 'entra-user';
const entraFound = {};
const entraName = (target) => entraFound[target] || (((directory.entra || {}).names || {})[target] || {}).name;
const GUID = /^[0-9a-f]{8}-([0-9a-f]{4}-){3}[0-9a-f]{12}$/i;

// members: true for editing a notification group (plain recipients only, no nested groups).
// must: with add-on recipient kinds, nothing is sent without a chosen recipient.
// nobody: here an empty list means nobody, not everyone; it is called whenever the choice changes.
// source: who raises an alarm. User groups come first, nobody is chosen at the start, and add-on kinds are left out.
// must 'choose': nobody is chosen at the start, and "everyone" has to be picked on purpose (still sent as an
// empty list). changed: called whenever the choice changes.
function picker(host, members, must, source, nobody, changed) {
  const state = [];
  const choose = must === 'choose';
  let touched = false;
  const required = () => !!must && ext.kinds.length > 0;
  // Without add-on kinds "everyone" and single recipients exclude each other.
  const put = (target) => {
    if (choose && !required()) {
      if (target === LOCAL) state.length = 0;
      else if (state.includes(LOCAL)) state.splice(state.indexOf(LOCAL), 1);
    }
    if (!state.includes(target)) state.push(target);
  };
  const drop = (i) => {
    const [gone] = state.splice(i, 1);
    if (choose && gone === LOCAL && kind.value === 'local') { kind.selectedIndex = 0; fill(); }
    draw();
  };
  // Add-on kinds may bring their own fields instead of the one text field.
  const editors = {};
  const editor = () => {
    const k = extKind(kind.value);
    if (!k || !k.editor) return null;
    return editors[k.kind] || (editors[k.kind] = k.editor(host.id + '-' + k.kind));
  };
  const own = h('div', { hidden: '', style: 'flex:1 1 320px;min-width:0' });
  const chips = h('div', { class: 'chips' });
  const choosing = h('summary', {});
  const kind = h('select', {});
  const value = h('input', { list: host.id + 'List', placeholder: 'PC-ACCOUNTING-*' });
  const list = h('datalist', { id: host.id + 'List' });
  const plus = h('button', { type: 'button', class: 'btn ghost small', onclick: () => plusAdd() }, '+');
  // "Computer": tick connected computers (several at once); "Computer pattern": free text such as PC-FIN-*.
  // "Entra group" and "Entra user": tick results of a search in the tenant.
  // Notification groups are ticked as well.
  const picking = () => kind.value === 'computer' || kind.value === 'team' || isEntra(kind.value);
  const filter = h('input', { type: 'search', placeholder: t('filter', 'Filter') });
  const checks = h('div', { class: 'checklist' });
  const picks = h('div', { class: 'picks', hidden: '' }, filter, checks);
  const note = (text) => checks.replaceChildren(h('div', { class: 'empty' }, text));
  const checkRow = (target, name, detail) => {
    const box = h('input', { type: 'checkbox' });
    box.checked = state.some((x) => x.toLowerCase() === target.toLowerCase());
    box.addEventListener('change', () => {
      const at = state.findIndex((x) => x.toLowerCase() === target.toLowerCase());
      if (box.checked && at < 0) put(target);
      if (!box.checked && at >= 0) state.splice(at, 1);
      draw();
    });
    return h('label', { class: 'check' }, box, h('span', {}, name, detail ? h('small', { class: 'hint', title: detail },
      ' ' + (detail.length > 60 ? detail.slice(0, 60).trimEnd() + '…' : detail)) : null));
  };
  // Results of the last Entra search, so ticking one redraws the list without asking again.
  let found = { key: '', rows: [] };
  let searching = null;
  const drawFound = () => {
    if (found.rows.length) checks.replaceChildren(...found.rows.map((r) => checkRow(r.target, r.name, r.detail)));
    else note(t('no_match', 'No match.'));
  };
  const searchEntra = (wait) => {
    const q = filter.value.trim(), type = kind.value, key = type + ':' + q;
    clearTimeout(searching);
    if (q.length < 2) return note(t('entra_search_hint', 'Type at least 2 characters of the name.'));
    if (found.key === key) return drawFound();
    searching = setTimeout(async () => {
      let rows, problem;
      if (GUID.test(q)) rows = [{ target: type + ':' + q.toLowerCase(), name: q.toLowerCase(), detail: 'ID' }];
      else {
        try {
          const d = await api('GET', '/api/admin/entra/search?kind=' + type.slice(6) + '&q=' + encodeURIComponent(q));
          rows = d.results.map((r) => ({ target: type + ':' + r.id.toLowerCase(), name: r.name || r.id, detail: r.detail }));
          for (const r of rows) entraFound[r.target] = r.name;
        } catch (e) { problem = e.message; }
      }
      // Meanwhile something else was typed or chosen: that search draws the list.
      if (key !== kind.value + ':' + filter.value.trim()) return;
      if (problem) return note(problem);
      found = { key, rows };
      drawFound();
    }, wait ? 300 : 0);
  };
  const drawChecks = (typed) => {
    if (isEntra(kind.value)) return searchEntra(typed);
    const q = filter.value.trim().toLowerCase();
    const team = kind.value === 'team', all = (team ? directory.teams : directory.computers) || [];
    const names = all.filter((n) => !q || n.toLowerCase().includes(q));
    if (names.length) checks.replaceChildren(...names.slice(0, 1000).map((n) => checkRow((team ? 'team:' : 'host:') + n, n)));
    else note(all.length || team ? t('no_match', 'No match.') : t('no_computers', 'No computer has connected yet.'));
  };
  filter.addEventListener('input', () => drawChecks(true));
  filter.addEventListener('keydown', (e) => { if (e.key === 'Enter') e.preventDefault(); });
  // What is typed or chosen but not yet added with +. It counts when the form is sent (see get), so it is shown.
  const pending = () => {
    if (picking()) return null;
    if (kind.value === 'local') return state.length ? null : LOCAL;
    const fields = editor();
    let v;
    try { v = fields ? fields.read() : value.value.trim(); } catch { return null; } // not a recipient yet
    const target = v && kind.value + ':' + v;
    return target && !state.includes(target) ? target : null;
  };
  const draw = () => {
    choosing.textContent = host.classList.contains('shut') ? t('recipients_by_kind', 'Choose by kind') : t('recipients_choose', 'Choose recipients');
    const next = pending();
    const waiting = next ? [h('span', { class: 'chip pending', title: next }, targetLabel(next))] : [];
    chips.replaceChildren(...(state.length || next
      ? state.map((target, i) => h('span', { class: 'chip', title: target }, targetLabel(target),
          h('button', { type: 'button', 'aria-label': t('remove_entry', 'Remove {name}').replace('{name}', () => targetLabel(target)), onclick: () => drop(i) }, '×'))).concat(waiting)
      : [h('span', { class: 'chip' }, members ? t('no_members', 'No members yet')
          : source || nobody || choose ? t('alarm_rule_no_source', 'Nobody chosen yet')
          : required() ? t('no_recipient', 'No recipient chosen') : everyone())]));
    if (choose && !state.includes(LOCAL) && next !== LOCAL) chips.append(h('button', { type: 'button', class: 'btn small ghost', 'data-all': '',
      onclick: () => { put(LOCAL); draw(); chips.querySelector('button').focus(); } }, everyone()));
    if (!picks.hidden) drawChecks();
    if (nobody) nobody(!state.length && !next);
    if (changed) changed();
  };
  const options = () => {
    const kinds = [['computer', t('kind_computer', 'Computer')], ['host', t('kind_host_pattern', 'Computer pattern')]];
    if (directory.directory) kinds.push(['group', t('kind_group', 'Group')], ['ou', t('kind_ou', 'OU')], ['user', t('kind_user', 'User')]);
    if (directory.entra) kinds.push(['entra-group', t('kind_entra_group', 'Entra group')], ['entra-user', t('kind_entra_user', 'Entra user')]);
    if (!members && (directory.teams || []).length) kinds.push(['team', t('kind_team', 'Notification group')]);
    if (source) {
      const order = ['group', 'entra-group', 'ou', 'user', 'entra-user', 'team', 'computer', 'host'];
      kinds.sort((a, b) => order.indexOf(a[0]) - order.indexOf(b[0]));
    } else if (!members) for (const k of ext.kinds) kinds.push([k.kind, k.label]);
    if (required()) kinds.push(['local', everyone()]);
    const chosen = kind.value;
    kind.replaceChildren(...kinds.map(([v, label]) => h('option', { value: v }, label)));
    // Groups are known only after signing in: until somebody chose a kind, a source starts with them.
    if (kinds.some(([v]) => v === chosen) && (!source || touched)) kind.value = chosen;
    fill();
  };
  const fill = () => {
    const pick = picking(), fields = editor();
    picks.hidden = !pick; value.hidden = pick || !!fields || kind.value === 'local'; plus.hidden = pick;
    own.hidden = !fields;
    if (fields) {
      if (own.firstChild !== fields.el) own.replaceChildren(fields.el); // replacing it would take the focus away
      fields.refresh();
    }
    if (pick) {
      filter.value = '';
      filter.placeholder = isEntra(kind.value) ? t('entra_search', 'Search in Entra ID') : t('filter', 'Filter');
      drawChecks();
    }
    const added = extKind(kind.value);
    const source = added ? added.options() : { group: directory.groups, ou: directory.ous, user: directory.users }[kind.value] || [];
    list.replaceChildren(...source.slice(0, 2000).map((v) => h('option', { value: v })));
    value.placeholder = added ? added.placeholder || '' : kind.value === 'host' ? 'PC-ACCOUNTING-*' : '';
  };
  // Returns whether something was added. An editor throws when its fields do not make a recipient.
  const add = () => {
    const fields = editor(), local = kind.value === 'local';
    const v = fields ? fields.read() : value.value.trim();
    if (!local && (!v || picking())) return false;
    const target = local ? LOCAL : kind.value + ':' + v;
    put(target);
    value.value = '';
    if (fields) fields.clear();
    draw();
    return true;
  };
  const plusAdd = () => { try { add(); } catch (e) { alert(e.message); } };
  kind.addEventListener('change', () => { touched = true; fill(); draw(); });
  value.addEventListener('input', draw);
  for (const type of ['input', 'change']) own.addEventListener(type, draw);
  value.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); plusAdd(); } });
  own.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); plusAdd(); } });
  const pick = [h('div', { class: 'row' }, kind, value, own, plus), list, picks];
  // Beside a rule list what is chosen comes first; class "fold": choosing more is folded away once somebody is chosen.
  const folded = host.classList.contains('fold') ? h('details', { class: 'folded', open: host.classList.contains('shut') ? null : '' }, choosing, ...pick) : null;
  host.replaceChildren(...(folded ? [chips, folded] : host.closest('.flowstep') ? [chips, ...pick] : [...pick, chips]));
  options(); draw();
  // Nothing goes to everyone by accident: a value typed but not yet added with + counts as added,
  // and a search without a tick is asked about instead of meaning "no recipients".
  const get = () => {
    // The kind "only this hub" left selected counts only when nothing else was chosen.
    if (kind.value !== 'local' || !state.length) add();
    if (!state.length && picking() && filter.value.trim()) {
      throw new Error(t('recipient_not_picked', 'Tick a recipient in the list or clear the search field.'));
    }
    if (choose && !required() && state.includes(LOCAL)) return [];
    if (!required() && (!choose || state.length)) return state.slice();
    if (!state.length) throw new Error(t('recipient_required', 'Choose a recipient first.'));
    // This hub's own computers together with others: an empty list would mean only them.
    const others = state.filter((x) => x !== LOCAL);
    return others.length && others.length < state.length ? ['host:*', ...others] : others;
  };
  // What is chosen or typed, only to see whether something changed (drafts).
  const peek = () => [...state, value.value.trim() ? pending() : null].filter((x) => x && (choose || x !== LOCAL));
  // For tiles and a search outside of the picker.
  const at = (target) => state.findIndex((x) => x.toLowerCase() === target.toLowerCase());
  return { get, peek, has: (target) => at(target) >= 0, toggle: (target) => { if (at(target) >= 0) drop(at(target)); else { put(target); draw(); } },
    open: () => { if (folded) folded.open = true; }, clear: () => { state.length = 0; if (kind.value === 'local' || source) { kind.selectedIndex = 0; touched = false; } for (const e of Object.values(editors)) e.clear(); fill(); draw(); },
    set: (list) => {
      state.length = 0; state.push(...(list.length || !(required() || choose) ? list : [LOCAL]));
      // The kind chosen fits the first entry: editing a rule for one computer shows computers.
      const first = state[0];
      if (first) {
        const [prefix, rest] = first === LOCAL ? ['local', ''] : [first.slice(0, first.indexOf(':')), first.slice(first.indexOf(':') + 1)];
        const wanted = prefix === 'host' && !/[*?]/.test(rest) ? 'computer' : prefix;
        if ([...kind.options].some((o) => o.value === wanted)) { kind.value = wanted; touched = true; fill(); }
      }
      if (folded && !host.classList.contains('shut')) folded.open = !first;
      draw();
    },
    refresh: () => { options(); draw(); },
    // For a text about what is chosen: null while nobody is, an empty list for everyone.
    chosen: () => { const all = peek(); return all.length === 1 && all[0] === LOCAL ? [] : all.length ? all : null; },
    rename: (from, to) => {
      state.forEach((x, n) => { if (x.toLowerCase() === from.toLowerCase()) state[n] = to; });
      draw();
    } };
}

let pickers = {};

// ---- how many desks, and stars ---------------------------------------------------------
// The server counts: a desk is a user at a connected computer, and nobody counts twice.
const reach = (() => {
  const known = new Map(), key = (list) => JSON.stringify(list.map((x) => x.toLowerCase()).sort());
  // Asks for lists of recipients; fresh: also for those it has a number for.
  async function ask(lists, fresh) {
    const want = [...new Map(lists.filter((l) => l.length <= 50).map((l) => [key(l), l]))].filter(([k]) => fresh || !known.has(k));
    for (let n = 0; n < want.length; n += 200) {
      const part = want.slice(n, n + 200);
      let got = [];
      try { got = (await api('POST', '/api/admin/reach', { recipients: part.map(([, l]) => l) })).reach; } catch { /* no number then */ }
      part.forEach(([k], i) => (got[i] ? known.set(k, got[i]) : known.delete(k)));
    }
  }
  const of = (list) => known.get(key(list));
  const ofAddon = (target) => !!extKind(target.slice(0, target.indexOf(':')));
  // Recipients nobody can count yet; those of an add-on are its own matter.
  const unknown = (list) => ((of(list) || {}).unknown || []).filter((x) => !ofAddon(x));
  const count = (list) => { const got = of(list); return got && !got.unknown.length ? got.count : null; };
  const text = (list) => { const n = count(list); return unknown(list).length ? t('reach_unknown', 'Number unknown') : n === null ? '' : desks(n); };
  const desks = (n) => fill(t('desks', '{n} desks', n), { n });
  // Asks a moment after the last change, then draws. lists(): what is on the page.
  function watch(lists, draw) {
    let wait = null, asked = 0, all = false;
    return (fresh) => {
      all = all || !!fresh; clearTimeout(wait);
      wait = setTimeout(async () => { if ($('side').hidden) return; /* signed out */ const n = ++asked, now = all; all = false; await ask(lists(), now); if (n === asked) draw(); }, 150);
    };
  }
  return { count, unknown, text, watch };
})();

// What stands behind the kind in the label of a recipient.
const shortLabel = (target) => { const label = targetLabel(target), cut = target === LOCAL ? -1 : label.indexOf(': '); return cut < 0 ? [label, ''] : [label.slice(cut + 2), label.slice(0, cut)]; };

// Recipients with a star are the tiles above the search; the server keeps them for all admins.
const stars = (() => {
  const all = () => directory.favourites || [], max = () => directory.favourites_max || 8;
  const at = (target) => all().findIndex((x) => x.target.toLowerCase() === target.toLowerCase());
  const can = (target) => /^(team|group|ou|entra-group):/.test(target);
  const note = (error) => { for (const el of document.querySelectorAll('.starnote')) {
    el.textContent = error || t('star_hint', 'Stars show up as tiles when sending.') + ' ' + fill(t('star_count', '{n} of {max} used.'), { n: all().length, max: max() });
    el.classList.toggle('bad', !!error);
  } };
  function draw() {
    for (const el of document.querySelectorAll('[data-star]')) { const on = at(el.dataset.star) >= 0; el.setAttribute('aria-pressed', String(on)); el.textContent = on ? '\u2605' : '\u2606'; }
    note();
  }
  async function change(target, what) {
    let got;
    try { got = await api('POST', '/api/admin/favourites', { target, ...what }); } catch (e) { return note(e.message); }
    directory.favourites = got.favourites;
    draw(); compose.bar(); teams.redraw();
  }
  const button = (target) => {
    const on = at(target) >= 0, label = fill(t('star_give', 'Show {name} as a tile'), { name: shortLabel(target)[0] });
    return h('button', { type: 'button', class: 'star', 'data-star': target, 'aria-pressed': String(on), 'aria-label': label, title: label,
      onclick: () => change(target, { star: at(target) < 0 }) }, on ? '\u2605' : '\u2606');
  };
  return { all, at, can, button, draw, move: (target, by) => change(target, { move: by }) };
})();

// ---- entries not saved yet ----------------------------------------------------------
// Every form, and what it held when it was last filled or saved; the settings keep that per page (setPages).
// They are filled from the server again when their page is opened: leaving them with changes asks first. A new message
// or a rule being written just stays in its form while another page is looked at.
const drafts = (() => {
  // Fields with an id; those that only choose what to show, or are saved some other way, do not count.
  const IGNORED = ['gSystem', 'iSearch', 'iTplMore', 'iScope'];
  const fields = (form) => [...$(form).elements].filter((el) => el.id && /^(INPUT|SELECT|TEXTAREA)$/.test(el.tagName) && !IGNORED.includes(el.id))
    .map((el) => [el.id, el.type === 'checkbox' ? el.checked : el.value]);
  const forms = {
    standard: () => [fields('alarmStandardForm'), pickers.alarm.peek(), pickers.alarmFallback.peek(), alarmSteps.peek()],
    alarmRule: () => [fields('alarmRuleForm'), pickers.ruleSources.peek(), pickers.ruleTargets.peek(), pickers.ruleFallback.peek(), ruleSteps.peek()],
    rule: () => [fields('ruleForm'), pickers.rule.peek()],
    integration: () => [fields('integrationForm'), pickers.integration.peek()],
    team: () => [fields('teamForm'), pickers.team.peek()],
    incident: () => [fields('incidentForm'), pickers.incident.peek()],
  };
  const base = {};
  const mark = (...names) => { for (const n of names) base[n] = JSON.stringify(forms[n]()); };
  const changed = (n) => (n === 'settings' ? setPages.changed() : n in base && base[n] !== JSON.stringify(forms[n]()));
  const mayDrop = (...names) => !names.some(changed)
    || confirm(t('unsaved_confirm', 'Your changes are not saved yet and will be lost. Continue anyway?'));
  // A notification group got a new name everywhere: that is no change made in a form.
  const rename = (from, to) => { for (const n of Object.keys(base)) base[n] = base[n].replaceAll(JSON.stringify(from), JSON.stringify(to)); setPages.rename(from, to); };
  return { mark, changed, mayDrop, rename, state: base, any: () => [...Object.keys(base), 'settings'].some(changed) || compose.waiting() };
})();
window.addEventListener('beforeunload', (ev) => { if (!$('side').hidden && drafts.any()) ev.preventDefault(); });

// ---- incidents -----------------------------------------------------------------

let severity = 'error';

function drawSeverity() {
  $('iSeverity').replaceChildren(...['error', 'warning', 'info'].map((v) =>
    h('button', { type: 'button', 'data-v': v, class: v === severity ? 'on' : '', 'aria-pressed': String(v === severity), onclick: () => { severity = v; drawSeverity(); $('iSeverity').querySelector('.on').focus(); drawPreview(); } },
      t('sev_' + v, v))));
}

// The label shown on the bar: own text, else the standard one of the server language.
const barLabel = (kind) => settings['label_' + kind] || t('bar_label_' + kind, '');
const barText = (label, title, message) =>
  (label ? label + ': ' : '') + title + (message && message !== title ? '  \u2013  ' + message.replace(/\s+/g, ' ') : '');

// The bar as the desks show it: the message being written, or else what is on them now. Several
// messages take turns in one bar, at the pace of the desks. A silent alarm is not repeated here in large type.
const stage = (() => {
  const SECONDS = 7;
  let list = [], at = '', paused = false, since = Date.now();
  const put = (id, text) => { if ($(id).textContent !== text) $(id).textContent = text; };
  function draw(turned) {
    const note = compose.writing(), i = list.find((x) => x.id === at) || list[0], bar = $('preview');
    $('stage').classList.toggle('bottom', settings.position === 'bottom');
    $('stage').classList.toggle('none', !note && !i);
    bar.hidden = !note && !i;
    $('stageTurns').hidden = !!note || list.length < 2;
    put('stageTitle', note ? t('stage_draft', 'This is how it will look') : i ? t('stage_live', 'This is how it looks right now') : t('stage_quiet', 'All quiet'));
    put('stageNote', note || (i ? t('stage_live_note', 'Every computer only shows what is meant for it.') : t('stage_none', 'Nothing is running, no desk shows a bar.')));
    if (note) {
      bar.className = 'bar ' + severity;
      return put('preview', barText(barLabel(severity), $('iTitle').value.trim() || t('title', 'Title'), $('iMessage').value.trim()));
    }
    if (!i) return;
    at = i.id;
    if (turned) { bar.classList.remove('turn'); void bar.offsetWidth; }
    bar.className = 'bar ' + i.severity + (turned ? ' turn' : '');
    put('preview', barText(barLabel(i.severity), i.title, i.message));
    put('stageTurn', fill(t('stage_turn', '{n} of {total}'), { n: list.indexOf(i) + 1, total: list.length }));
    put('stagePause', paused ? t('stage_resume', 'Continue') : t('stage_pause', 'Pause'));
  }
  function show(next) {
    list = next;
    if (!list.some((x) => x.id === at)) { at = ''; since = Date.now(); }
    draw();
  }
  function turn() {
    if (paused || document.hidden || list.length < 2 || compose.writing() || $('preview').matches(':hover')) { since = Date.now(); return; }
    if (Date.now() - since < SECONDS * 1000) return;
    since = Date.now();
    at = list[(list.findIndex((x) => x.id === at) + 1) % list.length].id;
    draw(true);
  }
  function init() {
    $('stagePause').addEventListener('click', () => { paused = !paused; since = Date.now(); draw(); });
    setInterval(turn, 500);
  }
  return { draw, show, init };
})();
const drawPreview = () => stage.draw();

// Silent alarms: whether anyone sees it and what was done to reach someone.
function alarmMeta(i, done) {
  const a = i.alarm;
  if (!a) return [];
  const out = a.test ? [h('span', { class: 'claimed' }, t('alarm_is_test', 'test alarm')
    + (a.test_as ? ' – ' + fill(t('alarm_test_as', 'checked as {user}'), { user: a.test_as }) : ''))] : [];
  if (a.plan) out.push(a.plan.rule ? fill(t('alarm_rule_name', 'Rule “{name}”'), { name: a.plan.rule }) : t('alarm_rule_standard', 'No rule, the standard settings apply'));
  const said = {
    fallback: () => t('alarm_went_fallback', 'nobody among the recipients was online – sent to the fallback recipients'),
    escalated: (e) => fill(t('alarm_went_step', 'escalated: step {n}'), { n: e.step }),
    claim_expired: () => t('alarm_claim_expired', 'no all-clear after taking care of it – sent to everyone again'),
  };
  out.push(...(a.events || []).filter((e) => said[e.kind]).map((e) => said[e.kind](e) + ' ' + when(e.at)));
  if (a.claimed_by) out.push(h('span', { class: 'claimed' }, fill(t('alarm_claimed', '{user} is taking care of it'), { user: a.claimed_by })
    + (a.claimed_at ? ' (' + when(a.claimed_at) + ')' : '')));
  if (a.unseen && !done && !a.claimed_by) out.push(h('span', { class: 'warn' }, t('alarm_unseen', 'Nobody online sees this alarm!')));
  return out;
}

// Which source ends a message on its own: only one still connected, and only for an event it can name again.
const endsWith = (i) => {
  const name = i.ext_key && (i.created_by || '').startsWith('monitoring:') ? i.created_by.slice(11) : '';
  return home.sources().some((g) => g.name === name) ? name : '';
};

function incidentRow(i, now) {
  const draft = i.status === 'draft', discarded = i.status === 'discarded';
  const done = i.status === 'resolved' || discarded;
  const waiting = i.status === 'active' && i.starts_at > now;
  const live = i.status === 'active' && !waiting, alarm = live && i.source === 'alarm';
  // Called off before it began: no desk ever showed it.
  const calledOff = i.status === 'resolved' && i.resolved_at < i.starts_at;
  const by = (who) => (actorLabel(who) ? ' ' + t('by', 'by') + ' ' + actorLabel(who) : '');
  const metaLine = [when(i.created_at) + by(i.created_by),
    t('to', 'to') + ' ' + (i.targets.length ? i.targets.map(targetLabel).join(', ') : everyone()),
    i.approved_by ? t('approved', 'approved') + by(i.approved_by) : null,
    i.changed_at ? t('changed_at', 'changed') + ' ' + when(i.changed_at) + by(i.changed_by) : null,
    live && i.starts_at - i.created_at > 60 ? fill(t('on_screen_since', 'on screen since {when}'), { when: when(i.starts_at) }) : null,
    waiting ? t('starts', 'Show from') + ' ' + when(i.starts_at) : null,
    i.ends_at && !done ? t('until', 'until') + ' ' + when(i.ends_at) : null,
    done && i.resolved_at ? (discarded ? t('discarded_at', 'discarded') : calledOff ? t('called_off_at', 'called off')
      : i.source === 'alarm' ? t('alarm_cleared_at', 'all-clear given') : t('resolved_at', 'resolved')) + ' ' + when(i.resolved_at)
      + by(i.resolved_by) : null,
    // For a discarded hub message, ends_at is when the provider resolved it too.
    discarded && i.ends_at ? t('provider_resolved', 'resolved by the service provider') + ' ' + when(i.ends_at) : null,
    // Whether it arrived; messages for others than this server's own computers are counted there.
    typeof i.reached === 'number' && !waiting && !calledOff && !i.targets.some((x) => extKind(x.slice(0, x.indexOf(':'))))
      ? fill(t('arrived_at', 'arrived on {n} desks', i.reached), { n: i.reached }) : null,
    ...alarmMeta(i, done),
    ...ext.meta.flatMap((fn) => fn(i) || []),
  ].filter(Boolean).map((p) => (p instanceof Node ? p : h('span', {}, p)));
  const act = (name, label, cls, fn) => h('button', { type: 'button', class: 'btn small ' + cls, 'data-act': name, onclick: fn }, label);
  const acts = [];
  if (draft) {
    acts.push(act('publish', t('publish', 'Publish'), '', () => change('POST', i.id + '/publish')));
    // What a service provider wrote is taken or declined as it is.
    if (i.source !== 'hub') acts.push(act('adapt', t('approve_adapt', 'Adapt…'), 'ghost', () => compose.approve(i)));
    // A monitoring alert without a rule waits here: a rule for it saves approving the next one.
    if (i.ext_key && !['alarm', 'hub', 'manual'].includes(i.source))
      acts.push(act('rule', t('rule_from', 'Make a rule from it'), 'ghost', () => ruleFrom.open({ incident: i.id })));
    acts.push(act('discard', t('discard', 'Discard'), 'ghost', () => {
      if (confirm(fill(t('discard_confirm', 'Discard “{title}”? Nobody will see this message.'), { title: i.title }))) change('DELETE', i.id);
    }));
  } else if (!done) {
    if (alarm && i.alarm && !i.alarm.claimed_by) acts.push(act('claim', t('claim', "I'll take care of it"), '', () => change('POST', i.id + '/claim')));
    // What an add-on has handed on to other servers does not change with it.
    const shared = live && i.targets.some((x) => extKind(x.slice(0, x.indexOf(':'))));
    if (!['alarm', 'hub'].includes(i.source) && !shared) acts.push(act('edit', t('message_change', 'Change'), 'ghost', () => compose.change(i, waiting)));
    // A silent alarm ends with the all-clear, a planned message is called off, any other one is resolved.
    acts.push(act('end', i.source === 'alarm' ? t('alarm_clear', 'Give the all-clear') : waiting ? t('call_off', 'Call off') : t('resolve', 'Resolve'),
      alarm || waiting ? 'ghost' : '', () => change('POST', i.id + '/resolve')));
  }
  else if (!discarded && i.source !== 'alarm') acts.push(act('reuse', t('message_reuse', 'Use again'), 'ghost', () => compose.reuse(i)));
  const text = i.message && i.message !== i.title ? i.message : '';
  if (live && !alarm) {
    const label = barLabel(i.severity), source = endsWith(i);
    return h('div', { class: 'item live ' + i.severity, 'data-key': i.id, 'data-version': i.version },
      h('div', { class: 'bar ' + i.severity }, h('strong', {}, (label ? label + ': ' : '') + i.title), text ? ' \u2013 ' + text : null),
      h('div', { class: 'under' }, h('div', { class: 'body' }, h('div', { class: 'meta' }, metaLine),
        source ? h('p', { class: 'self' }, fill(t('ends_itself', 'Ends on its own as soon as {source} reports that it is over.'), { source })) : null),
      h('div', { class: 'acts' }, acts)));
  }
  return h('div', { 'data-key': i.id, 'data-version': i.version, class: 'item ' + (alarm ? 'alarmcard' : draft ? 'draft' : discarded ? 'done discarded ' + i.severity + (i.ends_at ? ' over' : '') : done ? 'done ' + i.severity : i.severity) },
    h('div', { class: 'body' }, h('strong', {}, i.title), text ? h('p', {}, text) : null,
      h('div', { class: 'meta' }, metaLine)),
    acts.length ? h('div', { class: 'acts' }, acts) : null);
}

// Puts rows into a list that is brought up to date every few seconds: only a row that reads differently is
// replaced, and the button in use keeps the focus. A row that is gone gives it to the heading of the page.
function drawRows(id, rows, heading = 'homeTitle') {
  const box = $(id), at = document.activeElement;
  const focus = box.contains(at) && at.dataset.act ? [at.closest('[data-key]').dataset.key, at.dataset.act] : null;
  const old = new Map([...box.children].map((el) => [el.dataset.key, el]));
  const next = rows.map((row) => { const was = old.get(row.dataset.key); return was && was.outerHTML === row.outerHTML ? was : row; });
  for (const el of [...box.children]) if (!next.includes(el)) el.remove();
  next.forEach((el, n) => { if (box.children[n] !== el) box.insertBefore(el, box.children[n] || null); });
  if (!focus || box.contains(document.activeElement)) return;
  const row = next.find((el) => el.dataset.key === focus[0]);
  ((row && row.querySelector(`[data-act=${focus[1]}]`)) || $(heading)).focus({ preventScroll: true });
}

// ---- the start page: in words what is going on, and the first steps of a new server ----------------
const home = (() => {
  let sources = null, computers = 0, rules = 0, finished = false, asked = 0;
  // Today only the time, else with the date.
  const clock = (ts) => (new Date(ts * 1000).toDateString() === new Date().toDateString()
    ? new Date(ts * 1000).toLocaleTimeString(meta.language || undefined, { hour: '2-digit', minute: '2-digit' }) : when(ts));

  // "One outage is on screen and one approval is waiting for you."
  function headline(list, now) {
    const open = list.filter((i) => i.status === 'active' && i.starts_at <= now);
    const alarms = open.filter((i) => i.source === 'alarm'), shown = open.filter((i) => i.source !== 'alarm');
    const drills = alarms.filter((i) => i.alarm && i.alarm.test).length, held = list.filter((i) => i.status === 'draft').length;
    const parts = [], say = (key, fallback, n) => { if (n) parts.push(fill(t(key, fallback, n), { n })); };
    say('now_alarm', 'Silent alarms open: {n}', alarms.length - drills);
    say('now_drill', 'Test alarms open: {n}', drills);
    const kinds = new Set(shown.map((i) => i.severity)), kind = kinds.size === 1 ? shown[0].severity : '';
    say(kind && kind !== 'alarm' ? 'now_' + kind : 'now_messages', 'Messages on screen: {n}', shown.length);
    say('now_drafts', 'Approvals waiting for you: {n}', held);
    if (!parts.length) return t('stage_quiet', 'All quiet');
    const text = parts.map((p, n) => (n ? p[0].toLocaleLowerCase(meta.language) + p.slice(1) : p));
    try { return new Intl.ListFormat(meta.language, { type: 'conjunction' }).format(text); } catch { return text.join(', '); }
  }
  // The last event of every source, so that quiet is not mistaken for a source gone silent. It only names the time.
  function sourceLine() {
    const SHOWN = 4, list = (sources || []).slice().sort((a, b) => (b.last_seen || 0) - (a.last_seen || 0));
    const parts = list.slice(0, SHOWN).map((g) => h('span', {}, g.last_seen ? fill(t('home_source', '{name}: last event {when}'), { name: g.name, when: clock(g.last_seen) })
      : fill(t('home_source_none', '{name}: nothing received yet'), { name: g.name })));
    if (list.length > SHOWN) parts.push(h('span', {}, fill(t('home_sources_more', '{n} more', list.length - SHOWN), { n: list.length - SHOWN })));
    if (list.length) parts.push(h('span', {}, h('a', { href: '#monitoring' }, t('inbound_title', 'Inbound log'))));
    return parts;
  }
  function steps() {
    // A server with an add-on (the hub) is not set up this way.
    $('firstSteps').hidden = finished || !sources || ext.kinds.length > 0;
    if ($('firstSteps').hidden) return;
    const step = (key, done, title, label, href) => h('li', { 'data-key': key }, h('strong', {}, title), done ? h('div', { class: 'done' }, '\u2713 ' + t('first_done', 'Done'))
      : h('div', {}, h('a', { class: 'btn small', href, 'data-act': 'go' }, label)));
    drawRows('firstList', [
      step('computer', computers, '1. ' + t('first_computer', 'Connect the first computer'), t('sub_install', 'Install'), '#deploy/install'),
      step('source', sources.length, '2. ' + t('first_source', 'Connect the first source'), t('source_connect', 'Connect a source'), '#monitoring'),
      step('rule', rules, '3. ' + t('first_rule', 'Create the first rule'), t('rule_new', 'New rule'), '#rules/monitoring')]);
  }
  function draw(list, now) {
    const text = headline(list, now);
    if ($('homeTitle').textContent !== text) $('homeTitle').textContent = text; // read out only when it changes
    const line = sourceLine();
    if ($('homeSources').innerHTML !== h('p', {}, line).innerHTML) $('homeSources').replaceChildren(...line);
    steps();
  }
  // What the page needs besides the messages. The last answer stays when there is no new one.
  async function load() {
    const n = ++asked;
    try {
      const list = (await api('GET', '/api/admin/integrations')).integrations;
      if (!finished && !ext.kinds.length) {
        const [c, r] = await Promise.all([computers ? null : api('GET', '/api/admin/computers'), rules ? null : api('GET', '/api/admin/rules')]);
        if (c) computers = c.computers.length;
        if (r) rules = r.rules.length;
        finished = !!(computers && list.length && rules);
      }
      if (n === asked) sources = list;
    } catch { /* the messages are what counts */ }
  }
  return { load, draw, sources: () => sources || [] };
})();

async function change(method, path) {
  say('homeMsg', ''); // "Sent." is about the message before
  try { await api(method, '/api/admin/incidents/' + path); } catch (e) { refused(e); }
  loadIncidents();
}

function alertError(e) {
  if (e.status === 401 || e.status === 403) return showLogin();
  // A refusal (4xx) is said on the page; the console is for what went wrong unexpectedly.
  if (!(e.status >= 400 && e.status < 500)) console.error(e);
}

// Menus (details.menu): a click elsewhere or Esc closes them, so only one is open at a time.
document.addEventListener('click', (ev) => {
  for (const d of document.querySelectorAll('details.menu[open]')) if (!d.contains(ev.target)) d.open = false;
});
document.addEventListener('keydown', (ev) => {
  if (ev.key !== 'Escape') return;
  for (const d of document.querySelectorAll('details.menu[open]')) { d.open = false; d.querySelector('summary').focus(); }
});

// Something the user clicked was refused: say why, where there is no place for a message nearby.
function refused(e) {
  alertError(e);
  if (e.status !== 401 && e.status !== 403) alert(e.message);
}

// ---- silent alarms in this browser: badge on Messages and desktop notifications ---------

const alarmsKnown = new Set();
let alarmsPrimed = false;

// Remembers open alarms; notifies about new ones and about alarms nobody sees, but not about
// what was already open when the page was loaded.
function noteAlarms(incidents) {
  const open = incidents.filter((i) => i.source === 'alarm' && i.status === 'active');
  for (const i of open) {
    const unseen = i.alarm && i.alarm.unseen && !i.alarm.claimed_by;
    if (alarmsPrimed && !alarmsKnown.has(i.id)) notify(i.title, i.message, i.id);
    if (alarmsPrimed && unseen && !alarmsKnown.has(i.id + ':unseen')) notify(t('alarm_unseen', 'Nobody online sees this alarm!'), i.title, i.id + ':unseen');
    alarmsKnown.add(i.id);
    if (unseen) alarmsKnown.add(i.id + ':unseen');
  }
  alarmsPrimed = true;
  const waiting = open.filter((i) => !(i.alarm && i.alarm.claimed_by)).length;
  const button = $('nav').querySelector('[data-tab="incidents"]');
  button.classList.toggle('alarm', waiting > 0);
  if (waiting > 0) button.dataset.alarms = waiting; else delete button.dataset.alarms;
  const held = incidents.filter((i) => i.status === 'draft').length;
  const heldText = held ? fill(t('drafts_waiting', '{n} waiting for approval', held), { n: held }) : '';
  $('draftCount').hidden = !held;
  $('draftCount').replaceChildren(...(held ? [h('span', { 'aria-hidden': 'true' }, String(held)), h('span', { class: 'sr' }, ' ' + heldText)] : []));
  button.title = [waiting ? fill(t('alarms_open', '{n} silent alarms nobody has taken yet', waiting), { n: waiting }) : '', heldText].filter(Boolean).join(', ');
}

function notify(title, body, tag) {
  if (!('Notification' in window) || Notification.permission !== 'granted') return;
  try {
    const n = new Notification(title, { body: body || '', tag, requireInteraction: true });
    n.onclick = () => { window.focus(); go('incidents'); n.close(); };
  } catch { /* some browsers only allow notifications from a service worker */ }
}

async function watchAlarms() {
  if ($('side').hidden) return; // signed out
  loadTestMode();
  if (!$('tab-incidents').hidden) return; // Messages polls anyway
  try { noteAlarms((await api('GET', '/api/admin/incidents')).incidents); } catch { /* next round */ }
}

// ---- test alarms ---------------------------------------------------------------------

async function loadTestMode() {
  let m;
  try { m = await api('GET', '/api/admin/alarm/test'); } catch { return; }
  const on = m.until > m.now;
  drawTestBanner(m);
  $('sTestModeState').textContent = on
    ? fill(t('alarm_test_mode_until', 'Test mode is on until {time}: every alarm raised with the key combination is a test alarm.'), { time: when(m.until) })
    : t('alarm_test_mode_hint', 'For a drill, switch on test mode: for the next hour every alarm raised with the key combination is a test alarm.');
  $('sTestModeOn').hidden = on;
  $('sTestModeOff').hidden = !on;
}

// A running drill is shown on top of every page: until it ends, a real alarm looks like a test.
function drawTestBanner(m) {
  const on = m.until > m.now;
  const text = on ? fill(t('alarm_test_mode_until', 'Test mode is on until {time}: every alarm raised with the key combination is a test alarm.'), { time: when(m.until) }) : '';
  if ($('testBannerText').textContent !== text) $('testBannerText').textContent = text; // the same text again would be read out again
  if (!on) $('testBannerMsg').textContent = '';
  $('testBanner').hidden = !on || $('side').hidden;
}

async function setTestMode(minutes, msg = 'testMsg') {
  try { await api('POST', '/api/admin/alarm/test', { minutes }); say(msg, ''); } catch (e) { say(msg, e.message); }
  await loadTestMode();
}

// A test alarm goes to real people: the question names them. It runs with what is saved.
async function raiseTest(msg, computer, user = '') {
  if (!computer) return say(msg, t('alarm_test_need_computer', 'Enter a computer.'));
  say(msg, '');
  try {
    const d = await api('GET', '/api/admin/alarm/rule?' + new URLSearchParams({ computer, user }));
    if (!confirm(fill(t('alarm_test_confirm', 'Raise a test alarm from {computer} now? It goes to real people:'), { computer: d.computer.toUpperCase() })
      + '\n\n' + [planRule(d.plan), ...planLines(d.plan).map(([name, text]) => name + ': ' + text)].join('\n'))) return;
    await api('POST', '/api/admin/alarm/test/raise', { computer, user });
    say(msg, t('alarm_test_raised', 'Test alarm raised – see Messages.'), true);
  } catch (e) { say(msg, e.message); }
}

function drawNotifyState() {
  const supported = 'Notification' in window && window.isSecureContext;
  const state = supported ? Notification.permission : 'unsupported';
  $('sNotifyState').textContent = {
    granted: t('notify_on', 'On: this browser shows a notification for every new silent alarm, also in the background.'),
    denied: t('notify_denied', 'Blocked in this browser. Allow notifications for this site in the browser settings.'),
    default: t('notify_off', 'Off in this browser.'),
    unsupported: t('notify_unsupported', 'This browser cannot show notifications here (they need HTTPS).'),
  }[state];
  $('sNotify').hidden = state !== 'default';
}

// ---- a message by hand: recipients as tiles, a search over every kind, and when it can be sent ----------
// The same form changes a message that is on screen or planned, and holds a template while that is written.
const compose = (() => {
  const TILES = 8, HITS = 50;
  let entra = { q: '', rows: [], problem: '' }, wait = null, sending = false;
  const toggle = (target) => pickers.incident.toggle(target);
  // kind: 'new', 'change' (item, was: what it holds, planned), 'approve' (item, from: the alert and its patterns, over) or 'template' (id). kept: a message begun before.
  let mode = { kind: 'new' }, kept = null, applied = { state: '', id: '' };
  let templates = [], managing = false;

  // Everyone, and the recipients with a star; without stars the first groups.
  function tiles() {
    const box = $('iTiles'), starred = stars.all();
    const list = [[LOCAL, true], ...(starred.length ? starred.map((x) => [x.target, x.found]) : (directory.teams || []).slice(0, TILES).map((n) => ['team:' + n, true]))]
      .map(([target, found]) => [target, target === LOCAL ? everyone() : shortLabel(target)[0], found]);
    const key = JSON.stringify([list, meta.language]);
    if (box.dataset.key !== key) {
      const at = box.contains(document.activeElement) ? document.activeElement.dataset.target : null;
      box.dataset.key = key;
      box.replaceChildren(...list.map(([target, name, found]) => h('button', { type: 'button', 'data-target': target, disabled: found ? null : '', title: target === LOCAL ? null : targetLabel(target), onclick: () => toggle(target) },
        h('span', {}, name), found ? h('small', { 'data-count': target }) : h('small', {}, t('favourite_gone', 'not found')))));
      if (at) [...box.children].find((b) => b.dataset.target === at)?.focus({ preventScroll: true });
    }
    for (const b of box.children) b.setAttribute('aria-pressed', String(pickers.incident.has(b.dataset.target)));
  }

  // How many desks: beside every recipient offered, and on the button for those chosen together.
  const listOf = (target) => (target === LOCAL ? [] : [target]);
  const offered = () => [...document.querySelectorAll('#incidentForm [data-count]')];
  const count = reach.watch(() => { const now = pickers.incident.chosen(); return [...offered().map((el) => listOf(el.dataset.count)), ...(now ? [now] : [])]; }, () => { numbers(); button(); });
  function numbers() { for (const el of offered()) { const list = listOf(el.dataset.count), text = (reach.count(list) === 0 && strange(el.dataset.count)) || reach.text(list); if (el.textContent !== text) el.textContent = text; } }
  // A computer or a pattern typed that reaches nobody and fits none of the computers known: often a typing mistake.
  function strange(target) {
    const all = directory.computers;
    if (!target.startsWith('host:') || !all || all.length >= 5000) return ''; // the server names no more than that
    const name = target.slice(5), pattern = /[*?]/.test(name);
    const fits = new RegExp('^' + name.replace(/[.+^${}()|[\]\\]/g, '\\$&').replace(/\*+/g, '.*').replace(/\?/g, '.') + '$', 'i');
    return all.some((c) => fits.test(c)) ? '' : pattern ? t('pattern_no_match', 'fits no computer at present') : t('computer_unknown', 'not known');
  }

  // Everything known that fits, a name of a computer as typed (also with * and ?), and Entra ID.
  function matches(q) {
    const low = q.toLowerCase(), rows = [], add = (prefix, names) => { for (const n of names || []) if (rows.length < HITS && n.toLowerCase().includes(low)) rows.push(prefix + n); };
    if (low === everyone().toLowerCase()) rows.push(LOCAL);
    add('team:', directory.teams); add('group:', directory.groups); add('ou:', directory.ous); add('user:', directory.users); add('host:', directory.computers);
    // Kinds of an add-on with fields of their own are chosen below.
    for (const k of ext.kinds) if (!k.editor) add(k.kind + ':', k.options());
    if (entra.q === q) rows.push(...entra.rows);
    if (/^[^\s:,;]+$/.test(q) && (q.length > 2 || /[*?]/.test(q)) && !rows.some((x) => x.toLowerCase() === 'host:' + low)) rows.push('host:' + q);
    return rows;
  }
  function find() {
    const q = $('iSearch').value.trim(), box = $('iFound');
    box.hidden = !q; $('iStars').hidden = true;
    if (!q) return box.replaceChildren();
    const rows = matches(q);
    box.replaceChildren(...rows.map((target) => {
      const input = h('input', { type: 'checkbox', 'data-target': target, onchange: () => toggle(target) });
      const [name, kind] = shortLabel(target);
      return h('div', { class: 'hit' }, h('label', { class: 'check', title: target === LOCAL ? null : target.slice(target.indexOf(':') + 1) }, input,
        h('span', {}, name, kind ? h('small', { class: 'hint' }, ' ' + kind) : null), h('small', { class: 'hint', 'data-count': target })),
      stars.can(target) ? stars.button(target) : null);
    }));
    $('iStars').hidden = !box.querySelector('.star');
    numbers(); count();
    if (!rows.length) box.append(h('div', { class: 'empty' }, t('no_match', 'No match.')));
    if (entra.q === q && entra.problem) box.append(h('div', { class: 'empty' }, 'Entra ID: ' + entra.problem));
    checks();
    box.scrollIntoView({ block: 'nearest' }); // not below the button to send
  }
  const checks = () => { for (const el of $('iFound').querySelectorAll('input')) el.checked = pickers.incident.has(el.dataset.target); };
  function typed() {
    find();
    clearTimeout(wait);
    const q = $('iSearch').value.trim();
    if (!directory.entra || q.length < 2 || entra.q === q) return;
    wait = setTimeout(async () => {
      const next = { q, rows: [], problem: '' };
      try {
        const got = await Promise.all(['group', 'user'].map(async (kind) => (await api('GET', '/api/admin/entra/search?kind=' + kind + '&q=' + encodeURIComponent(q))).results
          .map((x) => { const target = 'entra-' + kind + ':' + x.id.toLowerCase(); entraFound[target] = x.name || x.id; return target; })));
        next.rows = got.flat();
      } catch (e) { next.problem = e.message; }
      if ($('iSearch').value.trim() !== q) return; // something else was typed meanwhile
      const at = document.activeElement.closest && document.activeElement.closest('#iFound') ? document.activeElement.dataset.target : null;
      entra = next; find();
      if (at) [...$('iFound').querySelectorAll('input')].find((el) => el.dataset.target === at)?.focus({ preventScroll: true });
    }, 300);
  }

  // ---- what the form holds
  const local = (ts) => { if (!ts) return ''; const d = new Date(ts * 1000); return new Date(d - d.getTimezoneOffset() * 60e3).toISOString().slice(0, 16); };
  const read = () => ({ name: $('iName').value, title: $('iTitle').value, message: $('iMessage').value, severity, targets: pickers.incident.peek(), start: $('iStart').value, end: $('iEnd').value });
  function put(x = {}) {
    $('incidentForm').reset(); severity = x.severity || 'error'; drawSeverity();
    for (const [id, key] of [['iName', 'name'], ['iTitle', 'title'], ['iMessage', 'message'], ['iStart', 'start'], ['iEnd', 'end']]) $(id).value = x[key] || '';
    // Nobody left is nobody chosen, never everyone.
    pickers.incident.clear(); if (x.targets && x.targets.length) pickers.incident.set(x.targets);
    $('iSchedule').open = !!(x.start || x.end);
    $('iGone').hidden = true; $('iConflict').hidden = true;
    find(); say('incidentMsg', ''); drawPreview();
  }
  const touched = () => drafts.changed('incident') && JSON.stringify(read()) !== applied.state;
  function back() {
    mode = { kind: 'new' }; applied = { state: '', id: '' };
    put(); drafts.mark('incident');
    if (kept) { put(kept.entry); applied = kept.applied; kept = null; }
    bar();
  }
  // Leaves a change or a template that is being written; false when somebody chose to stay.
  function leave() {
    if (mode.kind === 'new') return true;
    if (!drafts.mayDrop('incident')) return false;
    back();
    return true;
  }
  function enter(next, entry) {
    if (!leave()) return false;
    if (drafts.changed('incident')) kept = { entry: read(), applied };
    mode = next; managing = false; applied = { state: '', id: '' };
    put(entry); drafts.mark('incident'); mode.was = read(); bar();
    return true;
  }
  const holds = (i, planned) => ({ title: i.title, message: i.message, severity: i.severity, targets: i.targets.length ? i.targets : [LOCAL], start: planned ? local(i.starts_at) : '', end: local(i.ends_at) });
  function change(i, planned) { if (enter({ kind: 'change', item: i, planned }, holds(i, planned))) go('incidents/new'); }

  // ---- approving a message that waits, with other words or recipients, and a rule for the next time
  async function approve(i) {
    let from = null, gone = [];
    const [a, b] = await Promise.allSettled([api('GET', '/api/admin/rules/suggest?' + new URLSearchParams({ incident: i.id })),
      i.targets.length ? api('POST', '/api/admin/targets/check', { targets: i.targets }) : { gone: [] }]);
    if (a.status === 'fulfilled' && a.value.source) from = a.value; // without its source there is nothing a rule could be for
    if (b.status === 'rejected') return refused(b.reason);
    gone = b.value.gone;
    const entry = { title: i.title, message: i.message === i.title ? '' : i.message, severity: i.severity, targets: i.targets.length ? i.targets.filter((x) => !gone.includes(x)) : [LOCAL] };
    if (!enter({ kind: 'approve', item: i, from, over: '' }, entry)) return;
    if (from) $('iScope').replaceChildren(...from.choices.map((c) => h('option', { value: c.pattern }, t('rule_from_' + c.kind, c.kind))));
    if (gone.length) namesGone(gone, i.targets);
    bar(); go('incidents/new'); $('iTitle').focus({ preventScroll: true });
  }
  function namesGone(gone, all) {
    $('iGone').textContent = fill(t('recipients_gone', 'No longer there: {names}.'), { names: gone.map(targetLabel).join(', ') })
      + (gone.length === all.length ? ' ' + t('recipients_gone_all', 'Choose who should see it.') : '');
    $('iGone').hidden = false;
  }
  const withRule = () => mode.kind === 'approve' && !!mode.from && !mode.from.covered;
  // The all-clear came, or somebody else was faster: said at once, and nothing is sent from here.
  function seen(list) {
    if (mode.kind !== 'approve' || mode.over || sending) return;
    const i = list.find((x) => x.id === mode.item.id);
    if (i && i.status === 'draft') return;
    mode.over = i && i.approved_by ? fill(t('approve_done', '{name} has approved this alert meanwhile. Nothing was sent from here.'), { name: actorLabel(i.approved_by) })
      : t('approve_over', 'This alert is over or was discarded meanwhile. Nothing was sent.');
    $('iConflict').replaceChildren(h('p', {}, mode.over)); $('iConflict').hidden = false;
    say('incidentMsg', ''); bar();
    if (here.sub === 'new') $('iConflict').scrollIntoView({ block: 'nearest' });
  }
  async function sendApproval(rule) {
    const now = read(), was = mode.was, i = mode.item, body = {}, targets = pickers.incident.get();
    for (const key of ['title', 'message', 'severity']) if (now[key] !== was[key]) body[key] = now[key];
    if (JSON.stringify(targets) !== JSON.stringify(i.targets)) body.targets = targets;
    if (rule) body.rule = { pattern: $('iScope').value };
    try { await api('POST', '/api/admin/incidents/' + i.id + '/publish', body); } catch (e) {
      if (e.status === 409) try { mode.from = await api('GET', '/api/admin/rules/suggest?' + new URLSearchParams({ incident: i.id })); } catch { /* the message says it */ }
      if (e.status === 404) { sending = false; loadIncidents(); }
      throw e;
    }
    back(); home(rule ? t('approve_sent_rule', 'Sent. The rule for the next time is created.') : t('message_sent', 'Sent.'));
  }

  // Fills in the form from a template or a message that is over. Recipients that are gone are left out and named.
  async function take(x, question) {
    let gone = [];
    try { if (x.targets.length) gone = (await api('POST', '/api/admin/targets/check', { targets: x.targets })).gone; } catch (e) { refused(e); return false; }
    const held = mode.kind === 'approve' ? pickers.incident.peek() : null; // a template fills in the message that waits, too
    if ((!held && !leave()) || (touched() && !confirm(question))) return false;
    put({ ...x, targets: x.all ? [LOCAL] : held && !x.targets.length ? held : x.targets.filter((target) => !gone.includes(target)) });
    applied = { state: JSON.stringify(read()), id: x.id || '' };
    if (gone.length) namesGone(gone, x.targets);
    managing = false; bar();
    return true;
  }
  const useTemplate = (x) => take({ id: x.id, title: x.title, message: x.message, severity: x.severity, targets: x.targets, all: x.recipients === 'all' },
    fill(t('template_replace', 'Replace what you have entered with the template “{name}”?'), { name: x.name }));
  async function reuse(i) {
    if (await take({ title: i.title, message: i.message, severity: i.severity, targets: i.targets, all: !i.targets.length },
      fill(t('reuse_replace', 'Replace what you have entered with “{title}”?'), { title: i.title }))) go('incidents/new');
  }

  // ---- templates: the first ones as buttons, the others in a list, and the page to manage them
  const PILLS = 8;
  function pills() {
    const box = $('iTpls'), key = JSON.stringify([templates.map((x) => [x.id, x.name]), meta.language]);
    if (box.dataset.key !== key) {
      const at = box.contains(document.activeElement) ? document.activeElement.dataset.template : null;
      const pick = (id) => { const x = templates.find((one) => one.id === id); if (x) useTemplate(x); };
      box.dataset.key = key;
      box.replaceChildren(...templates.slice(0, PILLS).map((x) => h('button', { type: 'button', 'data-template': x.id, onclick: () => pick(x.id) }, x.name)));
      if (templates.length > PILLS) {
        const more = h('select', { id: 'iTplMore', 'aria-label': t('templates_more', 'More templates'), onchange: () => { const id = more.value; more.value = ''; pick(id); } },
          h('option', { value: '' }, t('templates_more', 'More templates')), ...templates.slice(PILLS).map((x) => h('option', { value: x.id, translate: 'no' }, x.name)));
        box.append(more);
      }
      if (at) [...box.children].find((el) => el.dataset.template === at)?.focus({ preventScroll: true });
    }
    const on = applied.id && !touched() ? applied.id : '';
    for (const el of box.querySelectorAll('button')) el.setAttribute('aria-pressed', String(el.dataset.template === on));
  }
  const toWhom = (x) => (x.recipients === 'all' ? everyone() : x.targets.length ? x.targets.map(targetLabel).join(', ') : t('template_choose', 'recipients are chosen when sending'));
  function drawTemplates() {
    const act = (name, label, fn, x, off) => h('button', { type: 'button', class: 'btn small ghost', 'data-act': name, 'aria-disabled': off ? 'true' : null,
      'aria-label': label + ': ' + x.name, title: name === 'up' || name === 'down' ? label : null, onclick: () => { if (!off) fn(); } }, name === 'up' ? '\u2191' : name === 'down' ? '\u2193' : label);
    drawRows('tplList', templates.length ? templates.map((x, n) => h('div', { class: 'item ' + x.severity, 'data-key': x.id, 'data-state': JSON.stringify(x) },
      h('div', { class: 'body' }, h('strong', {}, x.name), h('p', {}, x.title + (x.message ? ' \u2013 ' + x.message : '')), h('div', { class: 'meta' }, h('span', {}, t('sev_' + x.severity, x.severity)), h('span', {}, toWhom(x)))),
      h('div', { class: 'acts' }, act('up', t('rule_up', 'Up'), () => ask('POST', x.id + '/move', { by: -1 }), x, !n), act('down', t('rule_down', 'Down'), () => ask('POST', x.id + '/move', { by: 1 }), x, n === templates.length - 1),
        act('edit', t('message_change', 'Change'), () => writeTemplate(x), x),
        act('delete', t('delete', 'Delete'), () => { if (confirm(fill(t('template_delete_confirm', 'Delete the template “{name}”?'), { name: x.name }))) ask('DELETE', x.id); }, x))))
      : [h('div', { class: 'empty', 'data-key': 'none' }, t('templates_none', 'Your templates are listed here.'))], 'tplTitle');
  }
  // Every change answers with the list. Returns what was refused.
  async function ask(method, path, body) {
    say('tplMsg', '');
    try { templates = (await api(method, '/api/admin/templates' + (path ? '/' + path : ''), body)).templates; } catch (e) {
      alertError(e); say('tplMsg', e.message);
      if (method !== 'GET' && e.status === 404) try { templates = (await api('GET', '/api/admin/templates')).templates; } catch { /* the next time */ }
      bar();
      return e;
    }
    bar();
    return null;
  }
  async function addExamples() {
    const before = templates.length;
    if (await ask('POST', 'examples')) return;
    say('tplMsg', templates.length > before ? t('examples_added', 'Examples added.') : t('examples_there', 'All examples are there already.'), true);
  }
  function manage(on) { if (!leave()) return; managing = on; say('tplMsg', ''); bar(); $(on ? 'tplTitle' : 'iTitle').focus({ preventScroll: true }); window.scrollTo(0, 0); }
  function writeTemplate(x) {
    if (!enter({ kind: 'template', id: x ? x.id : '' }, x ? { ...x, targets: x.recipients === 'all' ? [LOCAL] : x.targets } : {})) return;
    if (here.sub !== 'new' || here.tab !== 'incidents') go('incidents/new');
    window.scrollTo(0, 0); $('iName').focus({ preventScroll: true });
  }
  async function saveTemplate() {
    const now = read(), id = mode.id;
    let targets = [], recipients = 'choose';
    if (pickers.incident.chosen()) { targets = pickers.incident.get(); recipients = targets.length ? 'list' : 'all'; }
    const known = new Set(templates.map((x) => x.id));
    const e = await ask(id ? 'PUT' : 'POST', id, { name: now.name, title: now.title, message: now.message, severity, recipients, targets });
    if (e) throw e;
    const saved = id || (templates.find((x) => !known.has(x.id)) || {}).id;
    back(); managing = true; bar(); say('tplMsg', t('saved', 'Saved.'), true);
    ([...$('tplList').children].find((el) => el.dataset.key === saved)?.querySelector('[data-act=edit]') || $('tplTitle')).focus();
  }

  // ---- changing a message
  async function saveChange() {
    const now = read(), was = mode.was, body = { version: mode.item.version };
    for (const key of ['title', 'message', 'severity']) if (now[key] !== was[key]) body[key] = now[key];
    if (now.start !== was.start) body.starts_at = toUnix(now.start);
    if (now.end !== was.end) body.ends_at = toUnix(now.end);
    try { await api('PUT', '/api/admin/incidents/' + mode.item.id, body); } catch (e) { if (e.status === 409) await conflict(); throw e; }
    back(); home(t('message_changed', 'Changed.'));
  }
  // Somebody else was faster: what the message says now stands above the form, what was entered stays.
  async function conflict() {
    const data = await api('GET', '/api/admin/incidents'), i = data.incidents.find((x) => x.id === mode.item.id);
    if (!i || i.status !== 'active') return;
    mode.item = i; mode.planned = i.starts_at > data.now;
    const entry = read(), fields = holds(i, mode.planned);
    mode.was = { ...entry, ...fields };
    $('iConflict').replaceChildren(h('p', {}, fill(t('change_conflict', '{name} changed this message meanwhile. It now says:'), { name: actorLabel(i.changed_by) })),
      h('p', {}, h('strong', {}, t('sev_' + i.severity, i.severity) + ': ' + i.title), i.message ? ' \u2013 ' + i.message : '',
        mode.planned ? ' \u00b7 ' + t('starts', 'Show from') + ' ' + when(i.starts_at) : '', i.ends_at ? ' \u00b7 ' + t('until', 'until') + ' ' + when(i.ends_at) : ''),
      h('p', { class: 'hint' }, t('change_conflict_hint', 'Saving replaces this with what you have entered.')),
      h('button', { type: 'button', class: 'btn small ghost', onclick: () => { put(fields); drafts.mark('incident'); mode.was = read(); bar(); $('iTitle').focus(); } }, t('change_take', 'Take over this state')));
    $('iConflict').hidden = false; $('iConflict').scrollIntoView({ block: 'nearest' });
  }

  // What is still missing, and the field for it.
  function missing() {
    if (mode.over) return [mode.over, $('iCancel')];
    if (mode.kind === 'template' && !$('iName').value.trim()) return [t('template_name_missing', 'Give the template a name first.'), $('iName')];
    if (!$('iTitle').value.trim()) return [t('title_missing', 'Enter a title first.'), $('iTitle')];
    if (mode.kind === 'change' && JSON.stringify(read()) === JSON.stringify(mode.was)) return [t('change_none', 'Nothing changed yet.'), $('iTitle')];
    if (['new', 'approve'].includes(mode.kind) && !pickers.incident.chosen()) return [t('recipient_required', 'Choose a recipient first.'), $('iTiles').firstChild];
    return null;
  }
  function bar() {
    if (!pickers.incident || !$('iTiles')) return; // still starting
    shape(); pills(); drawTemplates(); tiles(); checks(); numbers(); button(); count();
  }
  // Which parts of the page belong to what the form is for.
  function shape() {
    const { kind } = mode, show = (id, yes) => { $(id).hidden = !yes; }, text = (id, what) => { if ($(id).textContent !== what) $(id).textContent = what; };
    show('tplDesk', managing && here.sub === 'new'); show('iDesk', !managing || here.sub !== 'new');
    show('iTplBox', kind === 'new' || kind === 'approve'); show('iNameBox', kind === 'template'); show('iSchedule', kind === 'new' || kind === 'change');
    show('iTplManage', kind === 'new'); show('iRuleBox', withRule()); show('iOnce', withRule());
    const covered = kind === 'approve' && mode.from && mode.from.covered;
    show('iCovered', !!covered);
    if (covered && $('iCovered').dataset.rule !== covered.id + meta.language) {
      $('iCovered').dataset.rule = covered.id + meta.language;
      $('iCovered').replaceChildren(fill(t('approve_covered', 'Rule {n} “{rule}” covers this alert already. A second one would never apply.'), { n: covered.position, rule: covered.rule }), ' ',
        h('button', { type: 'button', class: 'linkbtn', onclick: () => { if (go('rules/monitoring')) monitoringRules.jump(covered.id); } }, fill(t('inbound_show_rule', 'Show rule {n}'), { n: covered.position })));
    }
    if (withRule()) {
      text('iPattern', $('iScope').value);
      for (const [n, c] of mode.from.choices.entries()) if ($('iScope').options[n]) $('iScope').options[n].textContent = t('rule_from_' + c.kind, c.kind);
    }
    show('iWhoBox', kind !== 'change'); show('iFixed', kind === 'change'); show('iStartBox', kind !== 'change' || mode.planned);
    text('iHeading', kind === 'approve' ? t('approve_title', 'Approve an alert') : kind === 'change' ? t('message_change_title', 'Change message') : kind === 'template' ? (mode.id ? t('template_change', 'Change template') : t('template_new', 'New template')) : t('message_new', 'Send a message by hand'));
    // On the start page only the title shows. What is changed or approved takes the whole page.
    const shut = here.sub !== 'new', alone = !shut && (managing || kind !== 'new');
    $('iDesk').classList.toggle('shut', shut); $('iDesk').classList.toggle('busy', kind !== 'new');
    if (shut) $('iTitle').setAttribute('aria-label', t('title', 'Title')); else $('iTitle').removeAttribute('aria-label'); // its label is folded away
    show('homeTop', !alone); show('homeLists', !alone);
    drawPreview();
    if (kind === 'change') text('iFixedTo', mode.item.targets.length ? mode.item.targets.map(targetLabel).join(', ') : everyone());
  }
  // What to say beside the preview while something is being written; empty when the live messages belong there.
  function writing() {
    if (mode.kind === 'new') return $('iTitle').value.trim() || $('iMessage').value.trim() ? t('stage_draft_note', 'Nobody sees it before you send it.') : '';
    if (here.sub !== 'new') return '';
    return mode.kind === 'change' ? t('stage_change_note', 'Nobody sees the change before you save it.') : mode.kind === 'template' ? t('templates_hint', 'A template fills in the form. It never sends anything by itself.') : t('stage_draft_note', 'Nobody sees it before you send it.');
  }
  function button() {
    const lack = missing(), now = mode.kind === 'change' ? null : pickers.incident.chosen(), at = startsLater();
    for (const id of ['iSend', 'iOnce']) $(id).setAttribute('aria-disabled', String(!!lack || sending));
    if ($('iOnce').textContent !== t('approve_once', 'Send this time only')) $('iOnce').textContent = t('approve_once', 'Send this time only');
    // Sending is possible all the same: they see it once they are there.
    const n = now ? reach.count(now) : null, unknown = now ? reach.unknown(now) : [];
    const why = lack ? lack[0] : unknown.length ? fill(t('reach_unknown_who', 'How many this reaches is unknown: {names}'), { names: unknown.map((x) => shortLabel(x)[0]).join(', ') })
      : mode.kind === 'template' ? (now ? '' : t('template_choose_hint', 'Without recipients you choose them when sending.'))
      : n === 0 ? t('reach_nobody', 'None of them is connected right now.') : '';
    if ($('iWhy').textContent !== why) $('iWhy').textContent = why;
    const text = withRule() ? (n ? fill(t('approve_send_rule', 'Send to {n} desks and create a rule', n), { n }) : t('approve_send_rule_0', 'Send and create a rule'))
      : !['new', 'approve'].includes(mode.kind) ? t('save', 'Save') : n ? fill(at ? t('plan_for_desks', 'Schedule for {n} desks', n) : t('send_to_desks', 'Send to {n} desks', n), { n }) : at ? t('send_planned', 'Schedule') : t('send', 'Send');
    if ($('iSend').textContent !== text) $('iSend').textContent = text;
    $('iHint').textContent = mode.kind === 'approve' ? [mode.item.created_by.replace(/^monitoring:/, ''), mode.from && [mode.from.host, mode.from.service].filter(Boolean).join(' / '), when(mode.item.created_at)].filter(Boolean).join(', ')
      : mode.kind === 'template' ? '' : mode.kind === 'change' && !mode.planned ? t('message_change_hint', 'The new text appears at once, without another sound.') : at ? fill(t('new_incident_planned', 'Appears on the chosen screens from {when}.'), { when: when(at) })
      : t('new_incident_hint', 'Appears on the chosen screens within a second.');
  }
  const startsLater = () => { const at = toUnix($('iStart').value); return at > Date.now() / 1000 ? at : 0; };
  function home(text) {
    go('incidents');
    if (text) say('homeMsg', text, true);
    $('homeTitle').focus({ preventScroll: true });
  }
  async function send(once) {
    if (sending) return;
    const lack = missing();
    if (lack) { lack[1].focus(); return; }
    const approving = mode.kind === 'approve', rule = withRule() && !once;
    if (mode.kind !== 'new' && !approving) {
      sending = true; say('incidentMsg', ''); bar();
      try { await (mode.kind === 'change' ? saveChange() : saveTemplate()); } catch (e) { say('incidentMsg', e.message); } finally { sending = false; bar(); }
      return;
    }
    let targets;
    try { targets = pickers.incident.get(); } catch (e) { return say('incidentMsg', e.message); }
    // With an add-on an empty list is only this server's own computers, not everyone.
    if ((!targets.length || targets.includes('host:*')) && !ext.kinds.length
      && !confirm(fill(t('send_all_confirm', 'Send “{title}” to every computer?'), { title: $('iTitle').value.trim() }))) return;
    sending = true; say('incidentMsg', ''); bar();
    try {
      if (approving) return await sendApproval(rule);
      const later = startsLater();
      await api('POST', '/api/admin/incidents', { title: $('iTitle').value, message: $('iMessage').value, severity, targets, starts_at: toUnix($('iStart').value), ends_at: toUnix($('iEnd').value) });
      sending = false;
      back();
      home(later ? t('message_planned', 'Planned.') : t('message_sent', 'Sent.'));
    } catch (e) { say('incidentMsg', e.message); } finally { sending = false; bar(); }
  }

  function init() {
    // Folded, nothing is sent: a click, Enter and the first letter unfold the form.
    const unfold = () => { if (here.sub !== 'new') { fresh(); $('iTitle').scrollIntoView({ block: 'nearest' }); return true; } return false; };
    $('incidentForm').addEventListener('submit', (ev) => { ev.preventDefault(); if (!unfold()) send(); });
    $('iTitle').addEventListener('click', unfold); $('iTitle').addEventListener('input', unfold);
    $('iOnce').addEventListener('click', () => send(true));
    $('iScope').addEventListener('change', bar);
    for (const id of ['iTitle', 'iMessage', 'iName']) $(id).addEventListener('input', () => { drawPreview(); say('incidentMsg', ''); bar(); });
    for (const id of ['iStart', 'iEnd']) $(id).addEventListener('input', bar);
    $('iTplManage').addEventListener('click', () => manage(true));
    $('tplDone').addEventListener('click', () => manage(false));
    $('tplNew').addEventListener('click', () => writeTemplate(null));
    $('tplExamples').addEventListener('click', addExamples);
    $('iSearch').addEventListener('input', typed);
    $('iSearch').addEventListener('keydown', (ev) => {
      if (ev.key === 'Escape' && $('iSearch').value) { ev.preventDefault(); $('iSearch').value = ''; find(); }
      if (ev.key !== 'Enter' && ev.key !== 'ArrowDown') return;
      ev.preventDefault(); // never sends the message
      $('iFound').querySelector('input')?.focus();
    });
    $('iFound').addEventListener('keydown', (ev) => { if (ev.key === 'Enter') { ev.preventDefault(); ev.target.click(); } });
    $('iCancel').addEventListener('click', () => {
      const { kind } = mode;
      if (kind !== 'new') { if (!leave()) return; if (kind !== 'template') return home(); managing = true; bar(); return $('tplTitle').focus(); }
      if (touched() && !drafts.mayDrop('incident')) return;
      back(); home();
    });
    setInterval(() => { if (here.sub === 'new' && !document.hidden) count(true); }, 15000);
  }
  // On the hub the recipients have fields of their own: they are open from the start.
  async function shown() {
    if (ext.kinds.length) pickers.incident.open();
    bar(); count(true); ask('GET');
    await refreshDirectory(); stars.draw(); bar(); // stars and groups of other admins
  }
  // The button for a new message: a change or a template being written is left, a message begun stays.
  const fresh = () => { if (!leave()) return; managing = false; go('incidents/new'); };
  function rename(from, to) {
    const swap = (text) => text.replaceAll(JSON.stringify(from), JSON.stringify(to));
    for (const x of [applied, ...(kept ? [kept.applied] : [])]) x.state = swap(x.state);
    if (kept) kept.entry = JSON.parse(swap(JSON.stringify(kept.entry)));
    mode = JSON.parse(swap(JSON.stringify(mode)));
  }
  return { init, bar, find, shown, change, approve, seen, reuse, fresh, rename, writing, template: writeTemplate, waiting: () => !!kept };
})();

let incidentsAsked = 0;
async function loadIncidents() {
  const n = ++incidentsAsked;
  let data;
  try { [data] = await Promise.all([api('GET', '/api/admin/incidents'), home.load()]); } catch (e) { return alertError(e); }
  if (n !== incidentsAsked) return; // a later answer is on its way
  noteAlarms(data.incidents);
  overdue.note();
  const part = (status) => data.incidents.filter((i) => i.status === status);
  const none = (text) => h('div', { class: 'empty', 'data-key': 'none' }, text);
  const show = (id, list, text) => drawRows(id, list.length || !text ? list.map((i) => incidentRow(i, data.now)) : [none(text)]);
  const begun = part('active').filter((i) => i.starts_at <= data.now), planned = part('active').filter((i) => i.starts_at > data.now);
  const waiting = part('draft');
  $('draftCard').hidden = !waiting.length;
  $('activeCard').hidden = !begun.some((i) => i.source !== 'alarm'); // that nothing runs is said above
  $('plannedCard').hidden = !planned.length;
  show('alarms', begun.filter((i) => i.source === 'alarm'));
  stage.show(begun.filter((i) => i.source !== 'alarm' && i.severity !== 'alarm'));
  show('active', begun.filter((i) => i.source !== 'alarm'), t('running_none', 'No message is on screen.'));
  show('drafts', waiting);
  show('planned', planned.sort((a, b) => a.starts_at - b.starts_at));
  // Declined hub messages stay in the history (marked black) so it shows what was turned down.
  show('history', part('resolved').concat(part('discarded')).sort((a, b) => b.resolved_at - a.resolved_at).slice(0, 15), t('history_none', 'Messages that are over are listed here.'));
  home.draw(data.incidents, data.now);
  compose.seen(data.incidents);
}

const toUnix = (value) => (value ? Math.floor(new Date(value).getTime() / 1000) : null);

// ---- monitoring ------------------------------------------------------------------

// The systems with a guide. The choice only helps with the name and the guide; it is not stored.
const SYSTEMS = [['Zabbix', 'zabbix', true], ['Checkmk', 'checkmk', true], ['PRTG', 'prtg', true], ['Nagios / Icinga', 'nagios-icinga'],
  ['Prometheus Alertmanager', 'alertmanager'], ['Grafana', 'grafana'], ['Uptime Kuma', 'uptime-kuma'], ['LibreNMS', 'librenms'],
  ['Microsoft 365', 'microsoft-365'], ['Azure Monitor', 'azure-monitor'], ['Power Automate', 'power-automate'], ['NinjaOne', 'ninjaone'], ['Atera', 'atera'],
  ['Datto RMM', 'datto-rmm'], ['N-able N-central', 'n-able'], ['Tactical RMM', 'tactical-rmm'], ['ConnectWise / Kaseya VSA / N-sight', 'other-rmm'],
  ['Zammad', 'zammad'], ['GLPI', 'glpi'], ['Znuny / OTRS', 'znuny-otrs'], ['Jira Service Management', 'jira-service-management'],
  ['ServiceNow', 'servicenow'], ['TOPdesk', 'topdesk'], ['curl', 'curl']];
const guideOf = (system) => {
  const de = meta.language === 'de', x = SYSTEMS.find(([, id]) => id === system);
  if (!x) return 'https://notiflag.de/' + (de ? 'doku' : 'en/docs') + '/monitoring/';
  return x[2] ? `https://notiflag.de/${de ? 'integrationen' : 'en/integrations'}/${x[1]}/`
    : `https://github.com/GerryCrooked/notiflag/blob/main/integrations/${x[1]}/README.md`;
};
// A name as a folder of the rules: "/" would make levels of it.
const folderName = (name) => name.replace(/\s*\/\s*/g, ' - ').trim();

// The sources (in the API: integrations): a card each, and the form that connects or changes one.
// The address is known only right after creating: secret holds the source it belongs to until then.
const sources = (() => {
  let list = [], m365 = null, id = null, shown = '', asked = 0;
  let secret = null; // { id, events: how many had arrived before it, safe: copied, or something arrived through it }
  const arrived = (g) => !!secret && secret.id === g.id && g.events > secret.events;
  let guessed = ''; // the name put in for the chosen system
  const find = (x) => list.find((g) => g.id === x);
  const card = (x) => [...$('integrations').children].find((el) => el.dataset.source === x);
  const lastText = (g) => fill(t('source_last', 'Last event: {when} ({count} in total)'), { when: when(g.last_seen), count: g.events });

  // Microsoft 365 service health is polled by the server and shown with its source, which needs no address.
  const polled = (name) => !!m365 && !!m365.configured && name.toLowerCase() === (m365.integration || '').toLowerCase();
  function m365Line(g) {
    if (!polled(g.name)) return null;
    if (m365.last_error) return h('p', { class: 'warn' }, t('m365_error', 'Microsoft 365:') + ' ' + m365.last_error);
    return h('p', {}, m365.last_ok ? fill(t('m365_ok', 'Microsoft 365 checked {when}, {count} open issues', m365.open.length), { when: when(m365.last_ok), count: m365.open.length })
      : t('m365_connecting', 'Microsoft 365: connecting…'));
  }
  // How many rules its alerts meet: those for it alone, and those for all sources.
  function rulesOf(g) {
    if (!ruleSource.ready()) return null;
    const all = monitoringRules.all();
    return h('p', { class: 'rulecount' }, fill(t('source_rules', 'Rules: {own} for this source, {all} for all sources'),
      { own: all.filter((r) => r.source === g.id).length, all: all.filter((r) => !r.source).length }));
  }
  const draw1 = (g) => h('div', { class: 'panel source' + (g.id === id && !$('sourceBox').hidden ? ' chosen' : ''), 'data-source': g.id },
    h('h3', {}, g.name),
    g.last_seen ? h('p', {}, lastText(g)) : h('p', { class: 'waits' }, t('source_waiting', 'Waiting for the first event')),
    h('p', {}, fill(t('source_rest', 'Without a rule: {what}'), { what: t('unmatched_' + g.unmatched, g.unmatched) })
      + (g.unmatched === 'ignore' ? '' : ' → ' + (g.targets.length ? g.targets.map(targetLabel).join(', ') : everyone()))),
    rulesOf(g),
    g.delay_seconds ? h('p', {}, fill(t('source_delay', 'Waits {seconds} s before showing'), { seconds: g.delay_seconds })) : null,
    m365Line(g),
    (g.missing_teams || []).map((name) => h('p', { class: 'warn' }, fill(t('integration_team_missing', 'Group “{name}” no longer exists: alerts without a rule reach nobody through it'), { name }))),
    h('div', { class: 'acts' },
      h('button', { type: 'button', class: 'btn small', 'data-act': 'rules', onclick: () => toRules(g.id) }, t('rules', 'Rules')),
      h('button', { type: 'button', class: 'btn small ghost', 'data-act': 'open', onclick: () => { if (g.id === id && !$('sourceBox').hidden) return show(); if (mayLeaveForm()) open(find(g.id)); } }, t('source_connection', 'Connection'))));
  // Only a card that reads differently is replaced, and keeps the focus: the cards refresh on their own.
  function draw() {
    const box = $('integrations');
    if (!list.length) {
      if (!box.querySelector('.empty') || box.dataset.lang !== meta.language) box.replaceChildren(h('div', { class: 'panel empty' }, t('no_integrations', 'Every source is listed here with its last event.')));
      box.dataset.lang = meta.language;
      return;
    }
    const at = document.activeElement, focus = box.contains(at) && at.dataset.act ? [at.closest('.source').dataset.source, at.dataset.act] : null;
    for (const el of [...box.children]) if (!find(el.dataset.source)) el.remove();
    list.forEach((g, n) => {
      const next = draw1(g), old = card(g.id);
      if (old && old.outerHTML === next.outerHTML) { if (box.children[n] !== old) box.insertBefore(old, box.children[n] || null); return; }
      if (old) old.remove();
      box.insertBefore(next, box.children[n] || null);
    });
    if (focus && !box.contains(document.activeElement)) card(focus[0])?.querySelector(`[data-act=${focus[1]}]`)?.focus({ preventScroll: true });
  }

  // ---- the form ----
  function bar() {
    if (!pickers.integration || !('integration' in drafts.state)) return; // still starting
    const g = find(id), changed = drafts.changed('integration'), saved = !!id && !changed;
    $('gHeading').textContent = g ? t('source_connection', 'Connection') + ': ' + g.name : t('source_connect', 'Connect a source');
    $('gSave').textContent = saved ? t('all_saved', 'Everything saved') : id ? t('save', 'Save') : t('create', 'Create');
    $('gSave').setAttribute('aria-disabled', String(saved));
    $('gRules').hidden = $('gDelete').hidden = !id;
    const fresh = secret && secret.id === id;
    $('tokenBox').hidden = !fresh;
    $('gAddressHint').hidden = !!fresh;
    $('gRenew').hidden = !g || !!fresh || polled(g.name);
    $('gAddressHint').textContent = id ? g && polled(g.name) ? t('source_address_none', 'Notiflag asks Microsoft 365 itself: this source needs no address.')
      : t('source_address_gone', 'The address was shown only when it was created. If it is lost or others know it, create a new one.')
      : t('source_address_later', 'The address appears here after “Create”, only this one time.');
    const system = $('gSystem').value, label = (SYSTEMS.find((x) => x[1] === system) || [])[0];
    $('gGuide').href = guideOf(system);
    $('gGuide').textContent = label ? fill(t('source_guide', 'Guide for {system}'), { system: label }) : t('source_guide_other', 'Guide for other systems');
    const text = !g ? '' : !g.last_seen ? t('source_waiting', 'Waiting for the first event') : fresh && !arrived(g) ? t('source_renewed_waiting', 'Nothing has arrived at the new address yet.') : fresh ? t('source_arrived', 'Connected: the first event has arrived.') : lastText(g);
    if ($('gArrival').textContent !== text) $('gArrival').textContent = text; // read out only when it changes
    $('gArrival').className = 'arrival' + (!g ? '' : !g.last_seen || (fresh && !arrived(g)) ? ' waits' : fresh ? ' there' : '');
  }
  function systems() {
    const was = $('gSystem').value;
    $('gSystem').replaceChildren(...SYSTEMS.map(([label, x]) => h('option', { value: x, translate: 'no' }, label)), h('option', { value: '' }, t('source_system_other', 'Other system')));
    $('gSystem').value = was;
  }
  function fillForm(g) {
    id = g ? g.id : null; shown = g ? key(g) : '';
    $('integrationForm').reset(); pickers.integration.clear(); say('integrationMsg', '');
    systems();
    if (g) {
      $('gName').value = g.name; $('gUnmatched').value = g.unmatched; $('gDelay').value = g.delay_seconds;
      pickers.integration.set(g.targets);
      const name = g.name.toLowerCase();
      $('gSystem').value = (SYSTEMS.find(([label]) => label.toLowerCase().split(' / ').some((x) => name.includes(x))) || ['', ''])[1];
    } else { $('gSystem').value = 'zabbix'; $('gName').value = guessed = 'Zabbix'; }
    drafts.mark('integration');
    bar();
  }
  // What the form shows of a source; the last event is not part of it.
  const key = (g) => JSON.stringify([g.name, g.unmatched, g.delay_seconds, g.targets]);
  const show = () => { $('sourceBox').hidden = false; $('sourceBox').scrollIntoView({ block: 'start' }); $('gName').focus({ preventScroll: true }); };
  function open(g) {
    if (secret && (!g || g.id !== secret.id)) forget();
    fillForm(g); $('sourceBox').hidden = false; draw(); show();
    if (!g) $('gSystem').focus({ preventScroll: true });
  }
  function forget() { secret = null; $('tokenUrl').textContent = $('tokenCurl').textContent = ''; }
  // Asks before entries or the address, shown only once, are lost.
  const keeps = () => !!secret && !secret.safe;
  const mayLeaveForm = () => $('sourceBox').hidden || (drafts.mayDrop('integration')
    && (!keeps() || confirm(t('source_address_confirm', 'The address will not be shown again, and you have not copied it. Continue anyway?'))));
  function shut() {
    const was = id;
    forget(); fillForm(null); $('sourceBox').hidden = true; draw();
    (card(was)?.querySelector('[data-act=open]') || $('sourceNew')).focus();
  }

  async function refresh() {
    if (document.hidden) return;
    const n = ++asked;
    let d;
    try { d = await api('GET', '/api/admin/integrations'); } catch { return; } // the log below says so
    if (n === asked) take(d.integrations);
  }
  // The form follows what others change, but never over what is being written.
  function take(next) {
    list = next;
    const g = id && find(id);
    if (g && arrived(g)) secret.safe = true;
    if (id && !g) {
      const written = drafts.changed('integration');
      forget();
      if (written) { id = null; say('integrationMsg', t('source_gone', 'This source has been deleted meanwhile. Your entries are still here: “Create” connects it anew.')); }
      else { fillForm(null); $('sourceBox').hidden = true; }
    } else if (g && key(g) !== shown && !drafts.changed('integration')) fillForm(g);
    draw(); bar();
  }
  async function load() {
    const n = ++asked;
    let d;
    try { d = await api('GET', '/api/admin/integrations'); } catch (e) { alertError(e); return null; }
    try { m365 = await api('GET', '/api/admin/m365'); } catch { /* status is informational */ }
    if (n === asked) take(d.integrations);
    return d.integrations;
  }

  // The rules its alerts meet; a new rule is for this source and goes into the folder with its name.
  function toRules(x) {
    const g = find(x);
    if (g && go('rules/monitoring')) monitoringRules.only(g.id);
  }

  function init() {
    systems();
    $('sourceNew').addEventListener('click', () => { if (!$('sourceBox').hidden && !id) return show(); if (mayLeaveForm()) open(null); });
    $('gSystem').addEventListener('change', () => {
      const label = (SYSTEMS.find((x) => x[1] === $('gSystem').value) || [''])[0];
      if (!id && (!$('gName').value.trim() || $('gName').value === guessed)) $('gName').value = guessed = label.replace(/ \/.*/, '');
      bar();
    });
    for (const ev of ['input', 'change', 'click']) $('integrationForm').addEventListener(ev, () => setTimeout(bar));
    $('integrationForm').addEventListener('submit', submit);
    $('gCancel').addEventListener('click', () => { if (mayLeaveForm()) shut(); });
    $('gRules').addEventListener('click', () => toRules(id));
    $('gDelete').addEventListener('click', remove);
    $('gRenew').addEventListener('click', renew);
    $('srcIoOpen').addEventListener('click', () => ioShow($('srcIo').hidden));
    $('srcExport').addEventListener('click', async () => { ioSay(''); try { await fetchFile('/api/admin/integrations/export', 'sources.json'); } catch (e) { alertError(e); ioSay(e.message); } });
    $('srcImport').addEventListener('click', () => $('srcFile').click());
    $('srcFile').addEventListener('change', pickFile);
    window.addEventListener('beforeunload', (ev) => { if (!$('side').hidden && (keeps() || ioKeeps())) ev.preventDefault(); });
  }
  const addressOf = (token) => location.origin + '/api/hooks/' + token;
  function reveal(g, token) {
    const url = addressOf(token);
    secret = { id: g.id, events: g.events || 0, safe: false };
    $('tokenUrl').textContent = url;
    $('tokenCurl').textContent = "curl -X POST '" + url + "' -H 'Content-Type: application/json' \\\n  -d '{\"status\":\"problem\",\"host\":\"mail01\",\"service\":\"SMTP\",\"message\":\"test\"}'";
    $('gCopyUrl').textContent = t('source_copy_address', 'Copy address'); $('gCopyTest').textContent = t('source_copy_test', 'Copy test command');
  }
  // For an address that is lost or known to others. Entries in the form stay as they are.
  async function renew() {
    const g = find(id);
    if (!g || !confirm(fill(t('source_renew_confirm', 'Create a new address for “{name}”? The old one stops working at once: until you enter the new one there, no alerts arrive. Rules and settings stay.'), { name: g.name }))) return;
    try { reveal(g, (await api('POST', '/api/admin/integrations/' + g.id + '/token')).token); } catch (e) { say('integrationMsg', e.message); if (e.status === 404) refresh(); return; }
    bar(); $('gCopyUrl').focus({ preventScroll: true }); $('tokenBox').scrollIntoView({ block: 'nearest' });
  }

  // ---- sources as a file ----
  const ioSay = (text, good) => say('srcIoMsg', text, good);
  let addresses = null; // of an import, shown only once: { safe }
  const ioKeeps = () => !!addresses && !addresses.safe;
  const ioShow = (open) => { $('srcIo').hidden = !open; $('srcIoOpen').setAttribute('aria-expanded', String(open)); };
  const settingText = (f, v) => (f === 'targets' ? (v.length ? v.map(targetLabel).join(', ') : everyone()) : f === 'unmatched' ? t('unmatched_' + v, v) : f === 'delay_seconds' ? fill(t('seconds_short', '{n} s'), { n: v }) : v);
  const FIELDS = { name: ['name', 'Name'], unmatched: ['unmatched', 'Alerts without a matching rule'], delay_seconds: ['delay', 'Wait before showing (seconds)'], targets: ['recipients', 'Recipients'] };
  async function pickFile() {
    const f = $('srcFile').files[0], box = $('srcPreview');
    $('srcFile').value = '';
    if (!f) return;
    ioSay('');
    let file, base = '';
    try { file = JSON.parse(await f.text()); } catch (e) { return ioSay(t('rules_import_not_json', 'The file is not valid JSON:') + ' ' + e.message); }
    const existing = h('select', { id: 'srcExisting', onchange: () => check() }, h('option', { value: 'skip' }, t('sources_skip', 'Skip')),
      h('option', { value: 'update' }, t('sources_update', 'Take over the settings, the address stays valid')));
    const result = h('div', { role: 'status' });
    const apply = h('button', { type: 'button', class: 'btn', id: 'srcApply', disabled: '', onclick: () => check(true) }, t('rules_import_apply', 'Apply'));
    const close = () => { box.hidden = true; box.replaceChildren(); };
    box.replaceChildren(h('h3', {}, fill(t('rules_import_title', 'Import “{file}”'), { file: f.name })),
      h('label', { for: 'srcExisting' }, t('sources_existing', 'Sources with the same name')), existing, result,
      h('div', { class: 'rtools' }, apply, h('button', { type: 'button', class: 'btn ghost', onclick: () => { close(); ioSay(''); $('srcImport').focus(); } }, t('cancel', 'Cancel'))));
    box.hidden = false;
    const what = (e) => ['unmatched', 'delay_seconds', 'targets'].map((k) => settingText(k, e[k])).join(' \u00b7 ');
    async function check(store) {
      if (store && ioKeeps() && !confirm(t('source_address_confirm', 'The address will not be shown again, and you have not copied it. Continue anyway?'))) return;
      apply.disabled = true;
      try {
        const d = await api('POST', '/api/admin/integrations/import', { file, existing: existing.value, apply: !!store, base: store ? base : '' });
        const counts = { new: d.new.length, changed: d.changed.length, unchanged: d.unchanged, skipped: d.skipped.length };
        if (d.applied) {
          close(); showAddresses(d.created); await load(); loadMonitoring();
          return ioSay(fill(t('sources_imported', 'Imported: {new} new, {changed} changed.'), counts), true);
        }
        base = d.base;
        const group = (title, items) => (items.length ? [h('strong', {}, title), h('ul', {}, items.map((x) => h('li', {}, x)))] : []);
        result.replaceChildren(h('p', {}, fill(t('sources_summary', '{new} new, {changed} changed, {unchanged} unchanged, {skipped} skipped'), counts)),
          ...group(t('sources_new', 'New, each with a new address'), d.new.map((e) => e.name + ': ' + what(e))),
          ...group(t('rules_import_changes', 'What changes'), d.changed.map((c) => c.name + ': ' + c.fields.map((x) => t(...FIELDS[x.field]) + ' ' + settingText(x.field, x.old) + ' \u2192 ' + settingText(x.field, x.new)).join('; '))),
          ...(d.problems.length ? [h('p', { class: 'msg bad' }, fill(t('rules_import_problems', '{count} problems: nothing is stored until the file is fixed.', d.problems.length), { count: d.problems.length })),
            h('ul', { class: 'problems' }, d.problems.map((p) => h('li', {}, (p.index == null ? '' : (p.source || '#' + (p.index + 1)) + ': ') + translateError(p.error))))] : []));
        apply.disabled = d.problems.length > 0 || !(d.new.length + d.changed.length);
      } catch (e) {
        if (e.status === 409) { await check(); return ioSay(e.message); }
        result.replaceChildren(); alertError(e); ioSay(e.message);
      }
    }
    check();
  }
  function showAddresses(created) {
    const box = $('srcAddresses'), list = created.filter((x) => !polled(x.name));
    box.hidden = !list.length; addresses = list.length ? { safe: false } : null;
    if (!list.length) return box.replaceChildren();
    const got = new Set(), took = (names) => { for (const n of names) got.add(n); if (addresses && got.size === list.length) addresses.safe = true; };
    const copy = async (button, text, ids) => { if (await copyText(text)) { took(ids); button.textContent = t('copied', 'Copied'); } };
    const button = (label, text, ids, cls = 'btn small ghost') => h('button', { type: 'button', class: cls, onclick: (ev) => copy(ev.currentTarget, text, ids) }, label);
    box.replaceChildren(h('h3', { tabindex: '-1' }, t('sources_addresses', 'The new addresses')), h('p', {}, h('strong', {}, t('sources_addresses_once', 'Copy them now: they are shown only once. Enter each one in its system.'))),
      h('ul', { class: 'addresses' }, list.map((x) => h('li', { 'data-source': x.id }, h('strong', { translate: 'no' }, x.name), h('code', {}, addressOf(x.token)), button(t('copy', 'Copy'), addressOf(x.token), [x.id])))),
      h('div', { class: 'rtools' }, button(t('copy_all', 'Copy all'), list.map((x) => x.name + '\t' + addressOf(x.token)).join('\n'), list.map((x) => x.id), 'btn'),
        h('button', { type: 'button', class: 'btn ghost', onclick: () => {
          if (ioKeeps() && !confirm(t('source_address_confirm', 'The address will not be shown again, and you have not copied it. Continue anyway?'))) return;
          addresses = null; box.hidden = true; box.replaceChildren(); $('srcImport').focus();
        } }, t('close', 'Close'))));
    box.querySelector('h3').focus({ preventScroll: true }); box.scrollIntoView({ block: 'nearest' });
  }

  async function submit(ev) {
    ev.preventDefault();
    if (id && !drafts.changed('integration')) return;
    try {
      const body = { name: $('gName').value, unmatched: $('gUnmatched').value, delay_seconds: Number($('gDelay').value) || 0, targets: pickers.integration.get() };
      let g;
      if (id) g = (await api('PUT', '/api/admin/integrations/' + id, body)).integration || { ...find(id), ...body };
      else {
        const made = await api('POST', '/api/admin/integrations', body);
        g = made.integration;
        reveal(g, made.token);
      }
      const fresh = !id, system = $('gSystem').value;
      id = g.id; shown = key(g);
      drafts.mark('integration');
      loadMonitoring();
      list = list.filter((x) => x.id !== id).concat(g);
      $('gSystem').value = system;
      bar();
      say('integrationMsg', t('saved', 'Saved.'), true);
      if (fresh) { $('gCopyUrl').focus({ preventScroll: true }); $('tokenBox').scrollIntoView({ block: 'nearest' }); }
    } catch (e) { say('integrationMsg', e.message); if (e.status === 404) refresh(); }
  }
  async function remove() {
    const g = find(id);
    if (!g) return;
    await monitoringRules.load(); // somebody else may have added some
    const own = monitoringRules.all().filter((r) => r.source === g.id).length;
    if (!confirm(fill(t('source_delete_confirm', 'Delete the source “{name}”?'), { name: g.name }) + '\n'
      + (g.last_seen ? lastText(g) : t('source_never', 'Nothing has arrived from it yet.')) + '\n\n'
      + t('source_delete_effect', 'Its alerts will be refused from then on. You end open messages from it by hand.')
      + (own ? '\n\n' + fill(t('source_delete_rules', '{count} rules are for this source only. They stay, but no longer apply.', own), { count: own }) : ''))) return;
    try { await api('DELETE', '/api/admin/integrations/' + g.id); } catch (e) { if (e.status !== 404) return say('integrationMsg', e.message); }
    list = list.filter((x) => x.id !== g.id);
    shut(); say('sourcesMsg', fill(t('source_deleted', 'Source “{name}” deleted.'), { name: g.name }), true);
    loadMonitoring();
  }
  // From another page: the connection of a source.
  async function visit(x) { await load(); const g = find(x); if (g && mayLeaveForm()) open(g); }
  return { init, load, refresh, bar, visit, all: () => list, redrawCards: draw, copied: () => { if (secret) secret.safe = true; }, redraw: () => { systems(); draw(); bar(); } };
})();

// The source of a rule: one integration by its id, or all of them (''). The id of a deleted one stays
// in its rules, which then fit nothing; the server still knows the name of most.
const ruleSource = (() => {
  let gone = null;
  const find = (id) => sources.all().find((g) => g.id === id);
  const missing = (id) => !!id && !find(id);
  const name = (id) => (find(id) || {}).name || (gone || {})[id] || '';
  const goneText = (id) => t('rule_source_gone', 'Source missing') + (name(id) ? ': ' + name(id) : '');
  const label = (id) => (!id ? t('rule_source_all', 'All sources') : missing(id) ? goneText(id) : name(id));
  const option = (value, text) => h('option', { value }, text);
  // The choices of a select, keeping the one made; the source of a rule stays one, even when it is gone.
  function options(pick, value = pick.value, more = []) {
    const next = [option('', t('rule_source_all', 'All sources')), ...sources.all().map((g) => option(g.id, g.name)), ...more];
    if (value && !next.some((x) => x.value === value)) next.push(option(value, label(value)));
    if (next.length !== pick.options.length || next.some((x, n) => x.value !== pick.options[n].value || x.text !== pick.options[n].text)) pick.replaceChildren(...next);
    pick.value = value;
  }
  return { missing, name, label, goneText, option, options, ready: () => gone !== null, loaded: (d) => { gone = d.gone_sources || {}; } };
})();

async function loadMonitoring() {
  const list = await sources.load();
  if (!list) return;
  ruleSource.options($('rSource'));
  await monitoringRules.load();
  inbound.start(list);
  ruleCheck.integrations(list);
}

// ---- inbound log -----------------------------------------------------------------
// What the sources sent and what became of it. New entries come in every 2 seconds while the
// page is open and not paused; the server counts repeats on one entry. Received data is shown as
// text only (h() never parses HTML).

const INBOUND_RESULTS = ['rule', 'published', 'draft', 'dropped', 'cancelled', 'duplicate', 'resolved', 'recovery_none', 'rejected', 'unrecognized'];
const inbound = (() => {
  const st = { entries: new Map(), seq: 0, paused: false, timer: null, open: new Set(), details: new Map(), days: 7, max: 5000, busy: false };
  let shown = false;
  const resultText = (e) => {
    const text = t('inbound_result_' + e.result, e.result);
    return e.result === 'rejected' && e.reason ? text + ': ' + t('inbound_reason_' + e.reason, e.reason) : text;
  };
  const time = (ts) => {
    const d = new Date(ts * 1000), today = new Date().toDateString() === d.toDateString();
    return d.toLocaleString(meta.language || undefined, today ? { timeStyle: 'medium' } : { dateStyle: 'short', timeStyle: 'medium' });
  };
  const ruleName = (id) => {
    const all = monitoringRules.all(), at = all.findIndex((r) => r.id === id);
    return at < 0 ? null : { n: at + 1, title: all[at].name || all[at].title };
  };
  const query = (since, limit = 200) => {
    const p = new URLSearchParams({ limit });
    if (since) p.set('since', since);
    if ($('ibIntegration').value) p.set('integration', $('ibIntegration').value);
    const result = $('ibDropped').checked ? 'dropped' : $('ibResult').value;
    if (result) p.set('result', result);
    if ($('ibText').value.trim()) p.set('q', $('ibText').value.trim());
    return '/api/admin/inbound?' + p;
  };
  function stepText(s) {
    switch (s.step) {
      case 'problem': case 'recovery': return fill(t('inbound_step_' + s.step, s.step + ' ({key})'), { key: s.key });
      case 'open': return t('inbound_step_open_' + s.status, s.status);
      case 'none_open': return t('inbound_step_none_open', 'No open message for it');
      case 'rule': return fill(t('inbound_step_rule', 'Rule {n} “{rule}” fits the {on}'), { n: s.position, rule: s.name || s.pattern, on: t('inbound_on_' + s.on, s.on) });
      case 'no_rule': return s.checked ? fill(t('inbound_step_no_rule', 'None of the {count} rules fits.', s.checked), { count: s.checked }) : t('inbound_step_no_rules', 'There are no rules.');
      case 'unmatched': return fill(t('inbound_step_unmatched', 'Set for alerts without a matching rule: {setting}'), { setting: t('unmatched_' + s.setting, s.setting) });
      case 'delay': return fill(t('inbound_step_delay', 'Shown after waiting {seconds} s'), { seconds: s.seconds });
      default: return s.step;
    }
  }
  const canRule = (e) => !['rejected', 'unrecognized'].includes(e.result) && !!(e.host || e.service || e.title || e.key);
  const showRule = (id) => { if (go('rules/monitoring')) monitoringRules.jump(id); };
  function body(e, d) {
    if (!d || d.failed) return h('p', { class: 'hint' }, d ? d.failed : '…');
    const links = [];
    const rule = e.rule && ruleName(e.rule);
    if (rule) links.push(h('button', { type: 'button', class: 'btn small ghost', 'data-act': 'show-rule', onclick: () => showRule(e.rule) }, fill(t('inbound_show_rule', 'Show rule {n}'), rule)));
    if (e.incident && e.result !== 'cancelled') links.push(h('button', { type: 'button', class: 'btn small ghost', onclick: () => go('incidents') }, t('inbound_show_message', 'Show messages')));
    if (canRule(e))
      links.push(h('button', { type: 'button', class: 'btn small ghost', 'data-act': 'rule-from', onclick: () => ruleFrom.open({ inbound: e.id }) }, t('rule_from', 'Make a rule from it')));
    if (e.problem !== null && e.problem !== undefined)
      links.push(h('button', { type: 'button', class: 'btn small ghost', 'data-act': 'check', onclick: () => ruleCheck.fromLog(e.id) }, t('alarm_which', 'Which rule applies?')));
    return h('div', {},
      d.format ? h('p', { class: 'hint' }, fill(t('inbound_format', 'Recognised as: {format}'), { format: d.format })) : null,
      d.path && d.path.length ? [h('strong', {}, t('inbound_path', 'How it was decided')), h('ol', {}, d.path.map((s) => h('li', {}, stepText(s))))] : null,
      links.length ? h('div', { class: 'acts' }, links) : null,
      h('strong', {}, t('inbound_received', 'Received data')),
      h('pre', {}, d.payload || ''));
  }
  // An alert as two rows: what happened, and below it, when opened, how it was decided.
  function rowsOf(e) {
    const what = [e.host && e.service ? e.host + ' / ' + e.service : e.host || e.service, e.title].filter(Boolean).join(' – ');
    const rule = e.rule ? ruleName(e.rule) : null, open = st.open.has(e.id);
    const toggle = h('button', { type: 'button', class: 'toggle', 'aria-expanded': String(open), 'data-act': 'toggle', onclick: () => flip(e.id) }, what || e.key || '–');
    const row = h('tr', { class: 'entry ' + e.result + (open ? ' open' : ''), 'data-entry': e.id },
      h('td', { title: when(e.at) }, time(e.last_at)),
      h('td', {}, e.integration_name || t('inbound_unknown_integration', 'unknown source')),
      h('td', {}, toggle, e.severity && e.problem ? h('span', { class: 'chip' }, t('sev_' + e.severity, e.severity)) : null,
        e.count > 1 ? h('span', { class: 'chip' }, fill(t('inbound_count', '{count} times, first {first}', e.count), { count: e.count, first: time(e.at) })) : null),
      h('td', {}, h('span', { class: 'res' }, resultText(e))),
      h('td', {}, rule ? h('button', { type: 'button', class: 'link', 'data-act': 'rule', 'data-template': '', title: fill(t('inbound_show_rule', 'Show rule {n}'), rule), onclick: () => showRule(e.rule) }, rule.n + '. ' + rule.title)
        : ['draft', 'published', 'dropped'].includes(e.result) && canRule(e) ? h('button', { type: 'button', class: 'link', 'data-act': 'rule-new', onclick: () => ruleFrom.open({ inbound: e.id }) }, t('inbound_make_rule', 'Create a rule')) : '–'));
    return open ? [row, h('tr', { class: 'detail', 'data-detail': e.id }, h('td', { colspan: '5' }, body(e, st.details.get(e.id))))] : [row];
  }
  async function flip(id) {
    if (st.open.delete(id)) return draw();
    st.open.add(id); draw();
    await fetchDetails(id);
  }
  async function fetchDetails(id) {
    const e = st.entries.get(id);
    if (!e || st.details.get(id)?.seq === e.seq) return;
    try { st.details.set(id, await api('GET', '/api/admin/inbound/' + id)); } catch (err) { st.details.set(id, { failed: err.message }); }
    draw();
  }
  // Rows that say the same stay as they are: focus, selected text and place are kept while new ones come in.
  function draw() {
    const box = $('ibList');
    const list = [...st.entries.values()].sort((a, b) => b.seq - a.seq).slice(0, 200);
    const at = box.contains(document.activeElement) ? document.activeElement : null;
    const focus = at && at.dataset.act ? [at.closest('tr').dataset.entry || at.closest('tr').dataset.detail, at.dataset.act] : null;
    const old = new Map([...box.children].map((el) => [el.dataset.entry ? 'e' + el.dataset.entry : 'd' + el.dataset.detail, el]));
    let place = box.firstChild;
    for (const next of list.flatMap(rowsOf)) {
      const k = next.dataset.entry ? 'e' + next.dataset.entry : 'd' + next.dataset.detail, was = old.get(k);
      old.delete(k);
      if (was && was.outerHTML === next.outerHTML) {
        if (was === place) place = place.nextSibling; else box.insertBefore(was, place);
        continue;
      }
      if (was) { if (was === place) place = place.nextSibling; was.remove(); }
      box.insertBefore(next, place);
    }
    for (const el of old.values()) el.remove();
    if (focus && !box.contains(document.activeElement)) box.querySelector(`[data-entry="${focus[0]}"] [data-act="${focus[1]}"], [data-detail="${focus[0]}"] [data-act="${focus[1]}"]`)?.focus({ preventScroll: true });
    const filtered = $('ibIntegration').value || $('ibResult').value || $('ibDropped').checked || $('ibText').value.trim();
    $('ibTable').hidden = !list.length; $('ibEmpty').hidden = !!list.length;
    $('ibEmpty').textContent = !st.days ? t('inbound_off', 'The inbound log is switched off.') : filtered ? t('inbound_none_filtered', 'No entries for this filter.') : t('inbound_none', 'Nothing received yet.');
    $('ibHint').textContent = fill(t('inbound_hint', 'What the sources sent and what became of it. Kept {days} days, at most {max} entries; only admins see it.', st.days), { days: st.days, max: st.max });
    $('ibState').textContent = st.paused ? t('inbound_paused', 'Paused') : t('inbound_live', 'Live');
    $('ibPause').textContent = st.paused ? t('inbound_resume', 'Resume') : t('inbound_pause', 'Pause');
  }
  async function fetchEntries(reset) {
    // A change of filter during a request: fetched again right after it, with the new filter.
    if (st.busy) { st.again = st.again || reset; return; }
    st.busy = true; st.again = false;
    try {
      const d = await api('GET', query(reset ? 0 : st.seq));
      if (reset) st.entries.clear();
      for (const e of d.entries) st.entries.set(e.id, e);
      st.seq = d.seq; st.days = d.days; st.max = d.max;
      if (reset || d.entries.length) draw();
      for (const e of d.entries) if (st.open.has(e.id)) fetchDetails(e.id); // the same alert again
    } catch (e) { $('ibState').textContent = e.message; } finally { st.busy = false; }
    if (st.again) fetchEntries(true);
  }
  // What the filters show, all of it, as a table for Excel. The separator is the one Excel takes in this language.
  async function csv() {
    say('srcIoMsg', '');
    try {
      const { entries } = await api('GET', query(0, 50000));
      if (!entries.length) return say('srcIoMsg', t('inbound_none_filtered', 'No entries for this filter.'));
      const sep = (1.5).toLocaleString(meta.language || undefined).includes(',') ? ';' : ',';
      const stamp = (ts) => { const d = new Date(ts * 1000); return new Date(d - d.getTimezoneOffset() * 60e3).toISOString().slice(0, 19).replace('T', ' '); };
      // A value from outside must never run as a formula: with the apostrophe Excel takes it as text.
      const cell = (v) => { const s = String(v ?? '').replace(/[\r\n\t]+/g, ' '); return '"' + (/^\s*[=+\-@\uff1d\uff0b\uff0d\uff20]/.test(s) ? "'" : '') + s.replace(/"/g, '""') + '"'; };
      const rows = [[t('inbound_col_time', 'Time'), t('inbound_col_first', 'First time'), t('inbound_col_count', 'Count'), t('inbound_integration', 'Source'), t('check_host', 'Host'), t('check_service', 'Service'),
        t('title', 'Title'), t('severity', 'Severity'), t('inbound_col_done', 'What Notiflag did'), t('inbound_col_rule', 'Rule')],
      ...entries.map((e) => { const rule = e.rule && ruleName(e.rule); return [stamp(e.last_at), stamp(e.at), e.count, e.integration_name || t('inbound_unknown_integration', 'unknown source'), e.host, e.service,
        e.title || e.key, e.severity && e.problem ? t('sev_' + e.severity, e.severity) : '', resultText(e), rule ? rule.n + '. ' + rule.title : '']; })];
      saveFile(new Blob(['\ufeff' + rows.map((r) => r.map(cell).join(sep)).join('\r\n') + '\r\n'], { type: 'text/csv;charset=utf-8' }), 'notiflag-inbound-log-' + today() + '.csv');
      say('srcIoMsg', fill(t('inbound_csv_done', '{count} entries exported.', entries.length), { count: entries.length }), true);
    } catch (e) { alertError(e); say('srcIoMsg', e.message); }
  }
  $('ibCsv').addEventListener('click', csv);
  function tick() {
    clearTimeout(st.timer);
    shown = !$('tab-monitoring').hidden;
    if (!shown) return;
    if (!st.paused && !document.hidden) fetchEntries(false);
    st.timer = setTimeout(tick, 2000);
  }
  function start(integrations) {
    const pick = $('ibIntegration'), chosen = pick.value;
    pick.replaceChildren(h('option', { value: '' }, t('inbound_all_integrations', 'All sources')),
      ...integrations.map((g) => h('option', { value: g.id }, g.name)));
    pick.value = integrations.some((g) => g.id === chosen) ? chosen : '';
    const result = $('ibResult'), was = result.value;
    result.replaceChildren(h('option', { value: '' }, t('inbound_all_results', 'All results')),
      ...INBOUND_RESULTS.map((r) => h('option', { value: r }, t('inbound_result_' + r, r))));
    result.value = was;
    $('ibDays').value = settings.inbound_log_days ?? 7; $('ibMax').value = settings.inbound_log_max ?? 5000;
    fetchEntries(true).then(tick);
  }
  let typing;
  const refilter = () => { st.open.clear(); fetchEntries(true); };
  $('ibIntegration').addEventListener('change', refilter);
  $('ibResult').addEventListener('change', () => { $('ibDropped').checked = false; refilter(); });
  $('ibDropped').addEventListener('change', () => { if ($('ibDropped').checked) $('ibResult').value = ''; refilter(); });
  $('ibText').addEventListener('input', () => { clearTimeout(typing); typing = setTimeout(refilter, 300); });
  $('ibPause').addEventListener('click', () => { st.paused = !st.paused; draw(); if (!st.paused) fetchEntries(false); });
  $('ibSave').addEventListener('click', async () => {
    if (Number($('ibDays').value) <= 0 && st.days && !confirm(t('inbound_keep_off_confirm', 'With 0 days nothing is logged any more, and all entries are deleted. Continue?'))) return;
    try {
      settings = await api('PUT', '/api/admin/settings', { inbound_log_days: Number($('ibDays').value), inbound_log_max: Number($('ibMax').value) });
      $('ibDays').value = settings.inbound_log_days; $('ibMax').value = settings.inbound_log_max;
      say('ibMsg', t('saved', 'Saved.'), true);
      fetchEntries(true);
    } catch (e) { say('ibMsg', e.message); }
  });
  $('ibClear').addEventListener('click', async () => {
    if (!confirm(t('inbound_clear_confirm', 'Delete all entries of the inbound log?'))) return;
    try {
      const d = await api('DELETE', '/api/admin/inbound');
      say('ibMsg', fill(t('inbound_cleared', '{count} entries deleted.', d.deleted), { count: d.deleted }), true);
      st.details.clear(); fetchEntries(true);
    } catch (e) { say('ibMsg', e.message); }
  });
  return { start, stepText, redraw: () => { if (st.entries.size || !$('tab-monitoring').hidden) draw(); } };
})();

// ---- computers -------------------------------------------------------------------

// Compares version numbers part by part, as numbers; unknown versions sort lowest.
function byVersion(a, b) {
  const parts = (v) => (v || '0').split('.').map((x) => parseInt(x, 10) || 0), pa = parts(a), pb = parts(b);
  for (let i = 0; i < Math.max(pa.length, pb.length); i++) if ((pa[i] || 0) !== (pb[i] || 0)) return (pa[i] || 0) - (pb[i] || 0);
  return 0;
}
const newer = (a, b) => byVersion(a, b) > 0;

// Every computer of the last 30 days in one list. What a computer does is worked out from what the server knows:
// its last contact, its goodbye and the reason given with it, and the list of those that stopped reporting.
const computers = (() => {
  const SHOWN = 500, CONNECTED = 90; // seconds: a client asks about every 25
  const ORDER = ['on', 'overdue', 'seen', 'off'], REASONS = ['', 'signout', 'sleep', 'shutdown'];
  let data = null, late = { computers: [], minutes: 5, active: 0 }, reference = '';
  let only = 'all', sort = { by: 'computer', down: false }, chosen = null, minutes = '', drawn = '';
  let detail = null, more = ''; // the computer chosen, with its users, and what is drawn of it
  const quiet = (c) => late.computers.find((x) => x.computer === c.computer);
  const stateOf = (c) => (c.signed_off_at >= c.last_seen ? 'off' : data.now - c.last_seen <= CONNECTED ? 'on' : quiet(c) ? 'overdue' : 'seen');
  // Several users may be there at once: a terminal server, or a PC on which users take turns.
  const shared = (c) => c.terminal || (c.users || []).length > 1;
  const byGroup = () => $('odGroup').value === 'groups';
  const outdated = (c) => !!(c.version && reference && newer(reference, c.version));
  const fits = (c, what) => what === 'all' || (what === 'old' ? outdated(c) : what === 'terminal' ? c.terminal : stateOf(c) === what);
  const words = (a, b) => a.localeCompare(b, meta.language || undefined, { numeric: true, sensitivity: 'base' });
  const COMPARE = {
    computer: (a, b) => words(a.computer, b.computer),
    user: (a, b) => (a.user === '') - (b.user === '') || words(userText(a), userText(b)),
    state: (a, b) => ORDER.indexOf(stateOf(a)) - ORDER.indexOf(stateOf(b)) || (stateOf(a) === 'off' ? REASONS.indexOf(a.off_reason || '') - REASONS.indexOf(b.off_reason || '') : 0) || b.last_seen - a.last_seen,
    version: (a, b) => byVersion(a.version, b.version), // the oldest first
  };
  // What counts is the proven account, not the version: the version only explains why there is none.
  const entraText = (c) => (c.entra ? t('entra_verified', 'Entra ID verified')
    : newer(data.entra_min_version, c.version) ? fill(t('entra_client_old', 'client too old for Entra ID (needs {version})'), { version: data.entra_min_version })
    : t('entra_unverified', 'no Entra ID sign-in'));
  const usersText = (n) => fill(t('pc_users', '{n} users', n), { n });
  const userText = (c) => (!shared(c) ? c.user || '\u2013' : (c.users || []).length ? usersText(c.users.length) : '\u2013');
  const offText = (c) => (c.off_reason === 'shutdown' ? t('pc_shutdown', 'Switched off') : c.off_reason === 'sleep' ? t('pc_sleep', 'Asleep') : t('pc_off', 'Signed off'));
  // One sentence on what the state means, where it does not speak for itself.
  const stateHint = (c) => ({ overdue: () => t('pc_overdue_hint', 'Gone without a goodbye: crash, no network, no power, or the client was closed.'),
    off: () => (c.off_reason === 'shutdown' ? t('pc_shutdown_hint', 'Shut down properly.') : c.off_reason === 'sleep' ? t('pc_sleep_hint', 'Reports again once it wakes up.')
      : t('pc_off_hint', 'Whether the computer is still running is not known.')) }[stateOf(c)] || (() => ''))();
  function stateText(c) {
    const s = stateOf(c);
    if (s === 'seen') return h('span', { class: 'st' }, fill(t('pc_seen', 'Last seen {when}'), { when: when(c.last_seen) }));
    const name = s === 'on' ? t('pc_on', 'Connected') : s === 'off' ? offText(c) : t('pc_overdue', 'Not reporting');
    return [h('span', { class: 'st ' + s }, name), s === 'on' ? null : h('small', {}, ' · ' + when(c.last_seen))];
  }
  const versionCell = (c, tag) => h(tag, { class: outdated(c) ? 'old' : '', title: outdated(c) ? fill(t('client_outdated', 'Older than {version}: update with the installer'), { version: reference }) : '' },
    c.version || t('version_unknown', 'unknown'), outdated(c) ? ' (' + t('pc_old', 'Outdated') + ')' : null);
  const row = (group) => (c) => h('tr', { class: c.computer === chosen ? 'chosen' : '' },
    h('td', {}, h('button', { type: 'button', class: 'pc', 'data-pc': group + '|' + c.computer, 'aria-pressed': String(c.computer === chosen), onclick: () => choose(c.computer) }, c.computer.toUpperCase()), c.terminal ? h('span', { class: 'chip ts' }, t('pc_terminal', 'Terminal server')) : null),
    // Under a group: how many of the users there belong to it.
    h('td', {}, group && (c.users || []).length > 1 ? fill(t('pc_users_of', '{n} of {all} users'), { n: c.groups.find((g) => g.target === group).users, all: c.users.length }) : userText(c), data.entra_min_version && !shared(c) ? h('small', {}, ' · ' + entraText(c)) : null),
    h('td', {}, stateText(c)),
    versionCell(c, 'td'));

  function rows(list) {
    if (!byGroup()) return list.slice(0, SHOWN).map(row(''));
    // A computer appears under every group of its users; those in none at the end.
    const by = new Map();
    for (const c of list) { const groups = (c.groups || []).map((g) => g.target); for (const g of groups.length ? groups : ['']) (by.get(g) || by.set(g, []).get(g)).push(c); }
    const names = [...by.keys()].sort((a, b) => (a === '') - (b === '') || targetLabel(a).localeCompare(targetLabel(b)));
    return names.flatMap((g) => [
      h('tr', { class: 'group' }, h('th', { colspan: '4' }, (g ? targetLabel(g) : t('overdue_no_group', 'In no group used as recipient')) + ' (' + by.get(g).length + ')')),
      ...by.get(g).slice(0, SHOWN).map(row(g))]);
  }
  function empty() {
    if (!data.computers.length) return [t('no_computers', 'No computer has connected yet.'), h('a', { class: 'btn small', href: '#deploy/install' }, t('sub_install', 'Install'))];
    return only === 'overdue' && !late.computers.length ? t('overdue_none', 'Every computer that is on reports regularly.') : t('pc_none', 'No computer matches.');
  }
  function draw() {
    if (!data) return;
    for (const b of $('cStates').children) {
      b.setAttribute('aria-pressed', String(b.dataset.state === only));
      b.querySelector('b').textContent = data.computers.filter((c) => fits(c, b.dataset.state)).length;
    }
    $('odTools').hidden = only !== 'overdue';
    for (const th of document.querySelectorAll('.pclist th[data-by]')) {
      if (th.dataset.by === sort.by) th.setAttribute('aria-sort', sort.down ? 'descending' : 'ascending'); else th.removeAttribute('aria-sort');
    }
    const text = $('cFilter').value.trim().toLowerCase();
    const list = data.computers.filter((c) => fits(c, only) && (!text || [c.computer, c.user, c.version, ...(c.users || [])].join(' ').toLowerCase().includes(text)))
      .sort((a, b) => (COMPARE[sort.by](a, b) || 0) * (sort.down ? -1 : 1) || words(a.computer, b.computer));
    // The list refreshes on its own: it is only replaced when it reads differently, and keeps focus and scroll position.
    const body = $('computers'), next = h('tbody', {}, list.length ? rows(list) : h('tr', {}, h('td', { colspan: '4', class: 'empty' }, empty())));
    if (next.innerHTML !== drawn || !body.children.length) {
      drawn = next.innerHTML;
      const at = document.activeElement, focus = body.contains(at) && at.dataset.pc;
      body.replaceChildren(...next.children);
      if (focus) [...body.querySelectorAll('.pc')].find((b) => b.dataset.pc === focus)?.focus({ preventScroll: true });
    }
    const latest = data.msi_version ? t('installer_version', 'installer on the server') + ' ' + data.msi_version : reference ? t('newest_client', 'newest client') + ' ' + reference : '';
    $('cCount').textContent = [list.length > SHOWN ? fill(t('pc_first', 'Showing the first {shown} of {count}; the filter finds the others.'), { shown: SHOWN, count: list.length }) : '',
      only === 'overdue' ? fill(t('overdue_count', '{count} of {active} computers active in the last 24 hours'), { count: late.computers.length, active: late.active })
        : fill(t('computers_30d', '{count} computers in the last 30 days', data.computers.length), { count: data.computers.length }),
      byGroup() ? t('pc_grouped_hint', 'A computer is listed under every group it belongs to.') : '', latest, data.entra_min_version ? fill(t('entra_count', '{n} with a verified Entra ID account'), { n: data.computers.filter((c) => c.entra).length }) : ''].filter(Boolean).join(' · ');
    drawChosen();
  }
  function drawChosen() {
    const c = chosen !== null && data.computers.find((x) => x.computer === chosen);
    if (chosen !== null && !c) chosen = null;
    $('pcBox').hidden = !c; $('pcDesk').classList.toggle('open', !!c);
    if (!c) return;
    $('pcName').textContent = c.computer.toUpperCase();
    $('pcTerminal').hidden = !c.terminal;
    $('pcHint').textContent = stateHint(c);
    const fact = (name, ...value) => [h('dt', {}, name), h('dd', {}, ...value)];
    $('pcFacts').replaceChildren(...fact(t('pc_state', 'Status'), ...[stateText(c)].flat().slice(0, 1)), ...fact(t('last_contact', 'Last contact'), when(c.last_seen)),
      ...fact(t('last_user', 'Last user'), c.user || '\u2013'), ...(data.entra_min_version && !shared(c) ? fact('Entra ID', entraText(c)) : []),
      ...fact(t('client_version', 'Client version'), versionCell(c, 'span')));
    drawMore(c);
  }
  // Groups and what is on screen come with a request of their own, for the computer chosen only.
  async function loadMore() {
    const name = chosen;
    if (name === null) return;
    let d;
    try { d = await api('GET', '/api/admin/computers/' + encodeURIComponent(name)); } catch (e) { if (e.status === 401) alertError(e); return; }
    if (name !== chosen) return;
    detail = d; drawChosen();
  }
  function drawMore(c) {
    const box = $('pcMore'), d = detail && detail.computer === c.computer ? detail : null, off = stateOf(c) === 'off';
    const title = (text) => h('h3', {}, text);
    const group = (x) => h('button', { type: 'button', class: 'btn small ghost', 'data-group': x, title: targetLabel(x), onclick: () => teams.open(x) }, shortLabel(x)[0]);
    const groups = (u) => (u.groups.length ? h('div', { class: 'chips' }, ...u.groups.map(group)) : h('p', { class: 'hint' }, t('overdue_no_group', 'In no group used as recipient')));
    const sees = (u) => (u.shows.length ? u.shows.map((i) => h('p', { class: 'sees' }, h('span', { class: 'dot ' + (i.status === 'resolved' ? 'resolved' : i.severity) }), h('strong', {}, t('sev_' + (i.status === 'resolved' ? 'resolved' : i.severity), i.severity) + ': '), i.title))
      : [h('p', { class: 'sees' }, h('span', { class: 'dot' + (d.connected ? ' resolved' : '') }), d.connected ? t('pc_calm', 'All quiet') : off ? t('pc_nothing', 'Nothing') : t('pc_unknown', 'Unknown, it does not answer'))]);
    const many = d && (d.terminal || d.users.length > 1);
    const next = h('div', {}, ...(!d ? [h('p', { class: 'hint' }, '\u2026')]
      : many ? [title(t('pc_who_sees', 'Who sees what right now?')), ...(off ? [h('p', {}, t('pc_nobody', 'Nobody is signed in.'))]
        : d.users.map((u) => h('div', { class: 'usercard' }, h('strong', {}, u.user || '\u2013'), groups(u), ...sees(u)))),
        h('p', { class: 'hint' }, t('pc_users_hint', 'Groups apply to each user, not to the whole server.'))]
      : [title(t('pc_groups', 'Belongs to')), groups(d.users[0]), title(t('pc_shows', 'Shows right now')), ...sees(d.users[0])]));
    // Drawn anew only when it reads differently, so the refresh does not take the focus away.
    if (next.innerHTML === more) return;
    more = next.innerHTML;
    const focus = box.contains(document.activeElement) && document.activeElement.dataset.group;
    box.replaceChildren(...next.children);
    if (focus) [...box.querySelectorAll('button')].find((b) => b.dataset.group === focus)?.focus({ preventScroll: true });
  }
  function choose(name) {
    if (chosen === name) return close();
    chosen = name; detail = null; draw(); loadMore();
    // In half a window the computer takes the place of the list.
    if (getComputedStyle($('pcBox').querySelector('.tolist')).display !== 'none') { $('pcName').focus({ preventScroll: true }); $('pcDesk').scrollIntoView({ block: 'start' }); }
  }
  function close() {
    const was = chosen; chosen = null; draw();
    [...document.querySelectorAll('.pclist .pc')].find((b) => b.dataset.pc.endsWith('|' + was))?.focus();
  }
  // The message being written keeps its text, and recipients somebody has already chosen for it.
  function send() {
    const target = 'host:' + chosen, begun = drafts.changed('incident');
    if (!go('incidents/new')) return;
    pickers.incident.set([...(begun ? pickers.incident.peek().filter((x) => x !== LOCAL && x !== target) : []), target]);
    if (!begun) drafts.mark('incident');
    drawPreview(); compose.bar(); $('iTitle').focus();
  }
  let asked = 0;
  async function load() {
    const n = ++asked;
    try {
      const [d, o] = await Promise.all([api('GET', '/api/admin/computers' + (byGroup() ? '?groups=1' : '')), overdue.get()]);
      if (n !== asked) return; // grouping was switched meanwhile
      data = d; late = o;
    } catch (e) { return alertError(e); }
    loadMore();
    // Clients older than the installer this server hands out are marked; without one, older than the newest client.
    reference = data.msi_version || data.computers.reduce((best, c) => (newer(c.version, best) ? c.version : best), '');
    if ($('odMinutes').value === minutes) $('odMinutes').value = minutes = String(late.minutes); // not over what is being typed
    draw();
  }
  async function saveMinutes() {
    try {
      const saved = await api('PUT', '/api/admin/settings', { overdue_minutes: Number($('odMinutes').value) });
      settings.overdue_minutes = saved.overdue_minutes;
      minutes = $('odMinutes').value;
      say('odMsg', t('saved', 'Saved.'), true);
      await load();
    } catch (e) { say('odMsg', e.message); }
  }
  const show = (what) => { only = what; $('cFilter').value = ''; chosen = null; draw(); };
  $('cStates').addEventListener('click', (e) => { const b = e.target.closest('[data-state]'); if (b) { only = b.dataset.state; say('odMsg', ''); draw(); } });
  document.querySelector('.pclist thead').addEventListener('click', (e) => {
    const th = e.target.closest('th[data-by]'); if (!th) return;
    sort = { by: th.dataset.by, down: sort.by === th.dataset.by && !sort.down }; draw();
  });
  $('cFilter').addEventListener('input', draw);
  $('odGroup').addEventListener('change', () => { if (byGroup()) load(); else draw(); });
  $('odMinutes').addEventListener('input', () => say('odMsg', ''));
  $('odSave').addEventListener('click', saveMinutes);
  $('pcSend').addEventListener('click', send);
  for (const b of $('pcBox').querySelectorAll('[data-close]')) b.addEventListener('click', close);
  return { load, show, redraw: draw };
})();

// ---- installation ----------------------------------------------------------------

// The client token is hidden in the commands on the page; copying takes the whole command.
const HIDDEN = '\u2022'.repeat(6);
const commands = {};
const showWay = () => { const way = $('dWays').querySelector(':checked').value;
  for (const el of document.querySelectorAll('[data-way]')) el.hidden = !el.dataset.way.split(' ').includes(way);
  $('dTokenHint').hidden = way === 'gpo';
};
$('dWays').addEventListener('change', showWay);

// The computers that came last: what one looks for right after installing.
function drawRecent(d) {
  const list = d.recent || [];
  $('dRecent').replaceChildren(...(list.length ? list.map((c) => h('li', {}, h('strong', {}, c.computer.toUpperCase()), h('small', {}, when(c.first_seen))))
    : [h('li', { class: 'hint' }, t('install_recent_none', 'No new computer in the last 30 days.'))]));
}
async function loadRecent() {
  try { drawRecent(await api('GET', '/api/admin/deploy')); } catch (e) { alertError(e); }
}

async function loadDeploy() {
  let d;
  try { d = await api('GET', '/api/admin/deploy'); } catch (e) { return alertError(e); }
  for (const el of document.querySelectorAll('[data-msi]')) el.hidden = !d.has_msi;
  $('dNoMsi').hidden = d.has_msi;
  $('dPackage').href = '/api/admin/client-package.zip?server=' + encodeURIComponent(location.origin);
  $('dMst').href = '/api/admin/client.mst?server=' + encodeURIComponent(location.origin);
  const command = (id, text) => { commands[id] = text(d.client_token); $(id).textContent = text(HIDDEN); };
  command('dInstall', (token) => 'msiexec /i Notiflag.msi SERVERURL=' + location.origin + ' CLIENTTOKEN=' + token + ' /qn');
  command('dUninstall', () => 'msiexec /x Notiflag.msi /qn');
  command('dScript', (token) => ".\\install-client.ps1 -ExePath .\\notiflag-client.exe -ServerUrl " + location.origin + " -Token '" + token + "'");
  $('dVersion').textContent = d.msi_version ? t('installer_version', 'installer on the server') + ' ' + d.msi_version : '';
  drawRecent(d);
  $('dGuide').href = 'https://notiflag.de/' + (meta.language === 'de' ? 'doku/softwareverteilung/' : 'en/docs/software-deployment/');
  showWay();
}

// ---- settings --------------------------------------------------------------------

// Field -> setting. A field belongs to the page it stands on.
const FIELDS = { sName: 'name', sSubtitle: 'subtitle', sColor: 'color', sLanguage: 'language', sPosition: 'position',
  sResolved: 'resolved_seconds', sHeight: 'height_px', sInitialHeight: 'initial_height_px', sInitialSeconds: 'initial_seconds',
  sRdpMode: 'rdp_mode', sHubMessages: 'hub_messages', sLabelError: 'label_error', sLabelWarning: 'label_warning', sLabelInfo: 'label_info', sLabelResolved: 'label_resolved', sLabelAlarm: 'label_alarm',
  sAlarmHotkey: 'alarm_hotkey',
  sClaimHint: 'label_claim_hint', sClaimed: 'label_claimed', sClearHint: 'label_clear_hint',
  sClaimQuestion: 'label_claim_question', sClearQuestion: 'label_clear_question',
  sAlarmCooldown: 'alarm_cooldown_seconds', sAlarmMinutes: 'alarm_minutes',
  sOfflineValue: 'offline_after_value', sOfflineUnit: 'offline_after_unit', sOfflineSeverity: 'offline_severity',
  sOfflineTitle: 'offline_title', sOfflineMessage: 'offline_message', sOfflineAdminTitle: 'offline_admin_title',
  sOfflineAdminMessage: 'offline_admin_message',
  sOfflineNoNetworkTitle: 'offline_no_network_title', sOfflineNoNetworkMessage: 'offline_no_network_message',
  sOfflineDnsTitle: 'offline_dns_title', sOfflineDnsMessage: 'offline_dns_message',
  sOfflineLocalNetworkTitle: 'offline_local_network_title', sOfflineLocalNetworkMessage: 'offline_local_network_message',
  sOfflineInternetTitle: 'offline_internet_title', sOfflineInternetMessage: 'offline_internet_message',
  sAllMonitors: 'all_monitors', sFullscreen: 'over_fullscreen', sOfflineEnabled: 'offline_enabled', sOfflineDismiss: 'offline_dismiss',
  sOfflineQuietAway: 'offline_quiet_away', sAlarmEnabled: 'alarm_enabled', sAlarmDouble: 'alarm_double_press', bkKeep: 'backup_keep' };

// The pages of the settings. Each knows what it held when it was filled, counts what is changed and saves
// only that; the bar at the bottom stands for the page on screen.
const setPages = (() => {
  const box = $('tab-settings'), SUBS = PAGES.settings;
  const base = {}; // page -> what is on it -> its value as JSON
  let last = null, saving = false, timer = 0; // last: the field used last, to give the focus back
  const pageOf = (sub) => box.querySelector(`.setpage[data-sub="${sub}"]`);
  const ids = Object.fromEntries(SUBS.map((sub) => [sub, Object.keys(FIELDS).filter((id) => pageOf(sub).contains($(id)))]));
  const read = (el) => (el.type === 'checkbox' ? el.checked : el.type === 'number' && el.value !== '' ? Number(el.value) : el.value);
  const write = (el, value) => { if (el.type === 'checkbox') el.checked = !!value; else el.value = value ?? ''; };
  const kinds = () => (soundInfo.kinds || []).filter((k) => $('sound-' + k));
  // Everything on a page that can be saved, by setting. Files count while one is chosen.
  function values(sub) {
    const v = Object.fromEntries(ids[sub].map((id) => [FIELDS[id], read($(id))]));
    if (sub === 'look') v['file:logo'] = $('sLogo').files.length;
    if (sub === 'bar') for (const k of kinds()) { v['sound_' + k] = $('sound-' + k).value; v['file:' + k] = $('soundFile-' + k).files.length; }
    if (sub === 'offline') {
      for (const [cause, off] of offline.causes()) v['off:' + cause] = off;
      v.offline_checks = offline.typed();
      v.offline_admin_recipients = pickers.offlineAdmins.peek();
    }
    return v;
  }
  const changes = (sub) => {
    if (!base[sub]) return [];
    const v = values(sub);
    return Object.keys(v).filter((k) => k in base[sub] && base[sub][k] !== JSON.stringify(v[k]));
  };
  const mark = (sub) => { base[sub] = Object.fromEntries(Object.entries(values(sub)).map(([k, v]) => [k, JSON.stringify(v)])); };
  const changed = () => SUBS.some((sub) => changes(sub).length);

  function fill(sub) {
    if (sub === 'look') { $('sLogo').value = ''; drawLanguages(); }
    for (const id of ids[sub]) { write($(id), settings[FIELDS[id]]); problem($(id), ''); }
    if (sub === 'offline') {
      offline.setOff(settings.offline_off || []);
      offline.setChecks(settings.offline_checks || []);
      pickers.offlineAdmins.set(settings.offline_admin_recipients || []);
      offline.draw();
    }
    if (sub === 'bar') for (const k of kinds()) { $('sound-' + k).value = settings['sound_' + k] || ''; $('soundFile-' + k).value = ''; $('sound-' + k).dispatchEvent(new Event('change')); }
    mark(sub);
  }
  // Pages with changes not saved yet keep them, unless all are to be filled again.
  function fillAll(all) {
    for (const sub of SUBS) if (all || !changes(sub).length) fill(sub);
    drawLanguages();
    loadSounds();
    bar();
  }
  // The languages to choose from may have changed; the one chosen stays.
  function drawLanguages() {
    const chosen = $('sLanguage').value;
    $('sLanguage').replaceChildren(...(meta.languages || [{ code: 'en', name: 'English' }])
      .map((l) => h('option', { value: l.code }, l.name === l.code ? l.code : l.name + ' (' + l.code + ')')));
    if (chosen) $('sLanguage').value = chosen;
  }

  // What is wrong stands right below the field, until something else is entered.
  function problem(el, text) {
    let note = $(el.id + 'Err');
    if (!note && !text) return;
    if (!note) {
      note = h('p', { class: 'msg bad fielderr', id: el.id + 'Err' });
      (el.closest('.row') || el).after(note);
    }
    note.textContent = text; note.hidden = !text;
    const others = (el.getAttribute('aria-describedby') || '').split(' ').filter((x) => x && x !== note.id);
    if (text) el.setAttribute('aria-invalid', 'true'); else el.removeAttribute('aria-invalid');
    const about = text ? [...others, note.id] : others;
    if (about.length) el.setAttribute('aria-describedby', about.join(' ')); else el.removeAttribute('aria-describedby');
  }
  function wrong(el) {
    const v = el.validity;
    if (v.valid) return '';
    if (el.type === 'number') return fill_(t('field_range', 'Enter a whole number from {min} to {max}.'), { min: el.min, max: el.max });
    return t('field_required', 'This field must not be empty.');
  }
  const fill_ = (text, v) => text.replace(/\{(\w+)\}/g, (m, k) => (k in v ? v[k] : m));
  // Shows a field wherever it stands: folded away, or below a cause not chosen.
  function reveal(el) {
    for (let d = el.closest('details'); d; d = d.parentElement.closest('details')) d.open = true;
    const cause = el.closest('[data-cause-box]');
    if (cause) offline.choose(cause.dataset.causeBox);
  }
  function jump(el) { reveal(el); el.focus({ preventScroll: true }); el.scrollIntoView({ block: 'center' }); }
  // Marks everything wrong on the page and goes to the first; false when there is something.
  function check(sub) {
    const bad = [];
    for (const id of ids[sub]) {
      const el = $(id), text = el.type === 'checkbox' ? '' : wrong(el) || (el.required && !String(el.value).trim() ? t('field_required', 'This field must not be empty.') : '');
      problem(el, text);
      if (text) bad.push(el);
    }
    if (sub === 'offline') bad.push(...offline.check());
    if (!bad.length) return true;
    bad.sort((a, b) => (a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING ? -1 : 1));
    jump(bad[0]);
    return false;
  }

  async function save(sub) {
    const list = changes(sub);
    if (saving || !list.length) return;
    tell('');
    if (!check(sub)) return tell(t('fields_check', 'Not saved: please check the marked entries.'));
    const now = values(sub), data = {};
    try {
      for (const k of list) {
        if (k.startsWith('off:')) data.offline_off = offline.off();
        else if (k === 'offline_admin_recipients') data[k] = pickers.offlineAdmins.get();
        else if (!k.startsWith('file:')) data[k] = now[k];
      }
    } catch (e) { reveal($('sOfflineAdmins')); return tell(e.message); }
    saving = true;
    let at = null;
    try {
      for (const k of list.filter((x) => x.startsWith('file:'))) {
        const kind = k.slice(5);
        at = $(kind === 'logo' ? 'sLogo' : 'soundFile-' + kind);
        await api('PUT', kind === 'logo' ? '/api/admin/logo' : '/api/admin/sounds/' + kind, at.files[0]);
        at.value = '';
      }
      at = 'alarm_hotkey' in data ? $('sAlarmHotkey') : null;
      if (Object.keys(data).length) await api('PUT', '/api/admin/settings', data);
      // Saved as sent; what was typed meanwhile still counts as a change.
      for (const k of list) base[sub][k] = JSON.stringify(k.startsWith('file:') ? 0 : now[k]);
      saving = false;
      await boot(true);
      done();
      tell(t('saved', 'Saved.'), true);
    } catch (e) {
      // The server names one thing: a file, or the key combination.
      if (e.status === 400 && at && (at.type === 'file' || e.message === t('err_hotkey', ''))) { problem(at, e.message); jump(at); }
      tell(e.message);
    } finally { saving = false; }
  }
  function discard() { fill(here.sub); tell(''); done(); }
  // The buttons of the bar go away: the focus returns to where it was.
  function done() {
    bar();
    if (document.activeElement && document.activeElement !== document.body && document.activeElement.checkVisibility()) return;
    const el = last && (last.isConnected ? last : last.id && $(last.id));
    const target = el && pageOf(here.sub)?.contains(el) && el.checkVisibility() && !el.disabled ? el : pageOf(here.sub)?.querySelector('h2');
    if (target) target.focus({ preventScroll: true });
  }
  function tell(text, good) {
    clearTimeout(timer);
    say('settingsMsg', text, good);
    if (good) timer = setTimeout(() => { say('settingsMsg', ''); bar(); }, 6000);
    bar();
  }
  const countText = (n) => fill_(t('set_changes', '{n} changes not saved', n), { n });
  function bar() {
    if (here.tab !== 'settings') return;
    const n = changes(here.sub).length;
    if (n && $('settingsMsg').classList.contains('good')) { clearTimeout(timer); say('settingsMsg', ''); }
    if ($('setCount').textContent !== (n ? countText(n) : '')) $('setCount').textContent = n ? countText(n) : '';
    for (const id of ['setSave', 'setDiscard']) $(id).hidden = !n;
    $('settingsBar').hidden = searching() || (!n && !$('settingsMsg').textContent);
    // The list says which other pages hold changes.
    for (const b of $('settingsNav').children) {
      const open = changes(b.dataset.sub).length;
      let note = b.querySelector('.open');
      if (!open) { if (note) note.remove(); continue; }
      if (!note) { note = h('small', { class: 'open' }); b.append(note); }
      if (note.textContent !== countText(open)) note.textContent = countText(open);
    }
  }

  // ---- search over all pages
  const plain = (text) => text.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();
  const searching = () => !!$('setSearch').value.trim();
  function hits() {
    const words = plain($('setSearch').value).split(/\s+/).filter(Boolean), found = [];
    for (const el of box.querySelectorAll('.set, .setfind, .setwide:not(.set)')) {
      const page = el.closest('.setpage');
      let away = false; // not there on this server, such as Entra ID
      for (let n = el; n !== page; n = n.parentElement) if (n.hidden && !n.dataset.causeBox) away = true;
      if (away) continue;
      const name = el.querySelector('h3, h4, label, strong').cloneNode(true);
      for (const x of name.querySelectorAll('.now, .num')) x.remove();
      const tab = $('settingsNav').querySelector(`[data-sub="${page.dataset.sub}"] strong`).textContent;
      const label = (el.classList.contains('sound') ? t('sounds', 'Sounds') + ': ' : '') + name.textContent.trim(), more = [el.textContent, ...[...el.querySelectorAll('[aria-label]')].map((x) => x.getAttribute('aria-label'))].join(' ');
      const rank = words.every((w) => plain(label).includes(w)) ? 0 : words.every((w) => plain(more).includes(w)) ? 1 : 2;
      if (rank < 2) found.push({ el, sub: page.dataset.sub, tab, label, rank });
    }
    return found.sort((a, b) => a.rank - b.rank);
  }
  function search() {
    const on = searching(), list = on ? hits() : [];
    $('setFound').hidden = !on;
    for (const sub of SUBS) pageOf(sub).hidden = on || sub !== here.sub;
    if (on) {
      $('setFoundTitle').textContent = list.length ? fill_(t('set_found', 'Results for “{text}”: {n}'), { text: $('setSearch').value.trim(), n: list.length })
        : t('set_found_none', 'No setting fits.');
      $('setHits').replaceChildren(...list.map((x) => h('button', { type: 'button', class: 'hit', onclick: () => show(x) }, h('strong', {}, x.label), h('small', {}, x.tab))));
    }
    bar();
  }
  // Opens the page of a hit and points at it.
  function show({ el, sub }) {
    $('setSearch').value = '';
    go('settings/' + sub);
    search();
    reveal(el);
    for (const x of box.querySelectorAll('.flashed')) x.classList.remove('flashed');
    el.classList.add('flashed');
    setTimeout(() => el.classList.remove('flashed'), 4000);
    const field = [...el.querySelectorAll('input, select, textarea, button, a[href]')].find((x) => x.checkVisibility() && !x.matches(':disabled'));
    if (!field) el.tabIndex = -1;
    (field || el).focus({ preventScroll: true });
    el.scrollIntoView({ block: 'center' });
  }

  function init() {
    for (const sub of SUBS) {
      const form = pageOf(sub).querySelector('form');
      // The button to save stands outside the form, so the browser does not send it on Enter. Only fields
      // that belong to the page save it, not the filter of the recipients.
      if (form) form.addEventListener('submit', (ev) => ev.preventDefault());
      if (form) form.addEventListener('keydown', (ev) => {
        const el = ev.target;
        if (ev.key !== 'Enter' || ev.isComposing || el.tagName !== 'INPUT' || el.type === 'file') return;
        ev.preventDefault();
        if (ids[sub].includes(el.id) || el.closest('.checkrow')) save(sub);
      });
      for (const type of ['input', 'change', 'click']) pageOf(sub).addEventListener(type, () => setTimeout(bar));
      pageOf(sub).addEventListener('input', (ev) => { if (ids[sub].includes(ev.target.id) || ev.target.type === 'file') problem(ev.target, ''); });
      pageOf(sub).addEventListener('focusin', (ev) => { last = ev.target; });
    }
    $('setSave').addEventListener('click', () => save(here.sub));
    $('setDiscard').addEventListener('click', discard);
    $('setSearch').addEventListener('input', search);
    $('setSearch').addEventListener('keydown', (ev) => {
      if (ev.key === 'Enter') { ev.preventDefault(); if (searching()) $('setHits').querySelector('button')?.click(); }
      if (ev.key === 'Escape' && searching()) { ev.preventDefault(); $('setSearch').value = ''; search(); }
    });
  }
  // Another page of the settings, or the settings opened: no search, nothing said yet.
  function shown() { $('setSearch').value = ''; tell(''); search(); }
  // The sounds are drawn again: choices not saved stay, new ones count from what the server has.
  const markSounds = () => { for (const k of kinds()) Object.assign(base.bar, { ['sound_' + k]: JSON.stringify(settings['sound_' + k] || ''), ['file:' + k]: '0' }); };
  const rename = (from, to) => { for (const page of Object.values(base)) for (const k of Object.keys(page)) page[k] = page[k].replaceAll(JSON.stringify(from), JSON.stringify(to)); };
  return { init, fillAll, changed, bar, shown, rename, markSounds };
})();

// ---- escalation steps of the silent alarm -------------------------------------------------

let stepSeq = 0;

// The list of steps in `host`, with its add button: for the standard settings and for a rule.
// changed: called whenever a recipient, or the number of steps, changes.
function stepsEditor(host, addButton, changed) {
  let steps = [];
  const number = () => {
    steps.forEach((e, n) => { e.number.textContent = fill(t('alarm_step', 'Step {n}'), { n: n + 1 }); });
    addButton.hidden = steps.length >= 10;
  };
  const add = (step) => {
    const last = steps.length ? Number(steps[steps.length - 1].minutes.value) || 0 : 0;
    const minutes = h('input', { type: 'number', min: 1, max: 1440, value: step.minutes || last + 5,
      'aria-label': t('alarm_step_minutes', 'Minutes after the alarm') });
    const mode = h('select', { 'aria-label': t('alarm_step_mode', 'To whom') },
      h('option', { value: 'targets' }, t('recipients', 'Recipients')),
      h('option', { value: 'all' }, t('alarm_step_all', 'to every computer')));
    mode.value = step.all ? 'all' : 'targets';
    const box = h('div', { id: 'sAlarmStep' + (++stepSeq), class: 'who fold' });
    const entry = { minutes, mode, number: h('strong', {}) };
    const gone = t('alarm_step_remove', 'Remove step');
    const remove = h('button', { type: 'button', class: 'btn ghost small drop', 'aria-label': gone, title: gone,
      onclick: () => { entry.row.remove(); steps = steps.filter((e) => e !== entry); number(); changed(); addButton.focus(); } }, '×');
    entry.row = h('div', { class: 'step' }, h('div', { class: 'row' }, entry.number, remove,
      h('span', {}, t('alarm_step_after', 'after')), minutes, h('span', {}, t('alarm_step_unit', 'min'))), mode, box);
    host.append(entry.row);
    entry.picker = picker(box, false, false, false, () => {}, changed);
    entry.picker.set(step.targets || []);
    const sync = () => { box.hidden = mode.value === 'all'; };
    mode.addEventListener('change', sync);
    sync();
    steps.push(entry);
    number();
  };
  addButton.addEventListener('click', () => { add({}); changed(); });
  return {
    set: (list) => { steps = []; host.replaceChildren(); for (const step of list) add(step); number(); },
    get: () => steps.map((e) => ({ minutes: Number(e.minutes.value), all: e.mode.value === 'all',
      targets: e.mode.value === 'all' ? [] : e.picker.get() })),
    peek: () => steps.map((e) => [e.minutes.value, e.mode.value, e.picker.peek()]),
    chosen: () => steps.map((e) => ({ minutes: Number(e.minutes.value), targets: e.mode.value === 'all' ? [] : e.picker.chosen() })),
    refresh: () => { for (const e of steps) e.picker.refresh(); },
    rename: (from, to) => { for (const e of steps) e.picker.rename(from, to); },
  };
}
let alarmSteps, ruleSteps;

// ---- rule lists: the silent alarm and monitoring ------------------------------------------
// Up to 5000 rules of each kind: a text filter (words, or tag:keyword), pages, export and import
// as JSON with a check before anything is stored, and deleting everything a filter shows.

const RULES_PAGE = 50;
let alarmRules, monitoringRules;
const parseTags = (text) => text.split(/[\s,;]+/).map((x) => x.trim().toLowerCase()).filter(Boolean);
const today = () => new Date().toISOString().slice(0, 10);
function saveFile(blob, name) {
  const a = h('a', { href: URL.createObjectURL(blob), download: name });
  document.body.append(a); a.click(); a.remove();
  setTimeout(() => URL.revokeObjectURL(a.href), 10000);
}
// Without HTTPS browsers offer no clipboard: the old way, through a field that is there for a moment.
async function copyText(text) {
  try { await navigator.clipboard.writeText(text); return true; } catch { /* below */ }
  const at = document.activeElement, field = h('textarea', { 'aria-hidden': 'true', style: 'position:fixed;opacity:0' });
  field.value = text; document.body.append(field); field.select();
  const ok = document.execCommand('copy');
  field.remove(); if (at) at.focus({ preventScroll: true });
  return ok;
}
// Fetches a file and offers it under the name the server gives it.
async function fetchFile(url, fallbackName, body) {
  const res = await fetch(url, body ? { method: 'POST', credentials: 'same-origin', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) }
    : { credentials: 'same-origin' });
  if (!res.ok) throw Object.assign(new Error(translateError(await res.text())), { status: res.status });
  const name = /filename="([^"]+)"/.exec(res.headers.get('Content-Disposition') || '');
  saveFile(await res.blob(), name ? name[1] : fallbackName);
}

function ruleList(o) {
  // o: { box, tools, base, empty, draw(rule, position, list), text(rule) for the filter, editing(), reset() }
  // never: the rules that never apply, by id, with the earlier rule that takes their place.
  // base: fingerprint of the list as shown, sent with an undo; lang: language of the last load.
  // The list stands beside its editor: o.show(id) opens a rule there, o.changed() is called after every
  // change of the list. io: a box above both for import and export, opened with ioButton.
  const st = { rules: [], never: new Map(), base: '', lang: null, max: 5000, filter: '', source: '', page: 0 };
  // Closed folders (by their name in lower case), kept in this browser.
  const closedKey = 'notiflag.closed.' + o.base;
  try { st.closed = new Set(JSON.parse(localStorage.getItem(closedKey) || '[]')); } catch { st.closed = new Set(); }
  const keepClosed = () => { try { localStorage.setItem(closedKey, JSON.stringify([...st.closed])); } catch { /* private mode */ } };
  const msg = h('div', { class: 'msg', role: 'status' });
  const filter = h('input', { type: 'search', class: 'rfilter', autocomplete: 'off',
    oninput: () => { st.filter = filter.value; st.page = 0; draw(); } });
  const count = h('span', { class: 'hint' });
  const pager = h('div', { class: 'pager' });
  const file = h('input', { type: 'file', accept: '.json,application/json', hidden: '', onchange: () => pick() });
  const deleteShown = h('button', { type: 'button', class: 'btn small danger', hidden: '', onclick: () => removeShown() });
  // What can be done with all rules a filter shows, as with those of a folder.
  const shownIds = () => shown().map(([r]) => r.id);
  const shownOn = h('button', { type: 'button', class: 'btn small ghost', hidden: '', onclick: () => bulk(shownIds(), 'on') });
  const shownOff = h('button', { type: 'button', class: 'btn small ghost', hidden: '', onclick: () => bulk(shownIds(), 'off') });
  const shownTag = h('button', { type: 'button', class: 'btn small ghost', hidden: '', onclick: () => askTag(shownIds()) });
  const shownExport = h('button', { type: 'button', class: 'btn small ghost', hidden: '', onclick: () => exportIds(shownIds()) });
  const openAll = h('button', { type: 'button', class: 'btn small ghost', hidden: '', onclick: () => { st.closed.clear(); keepClosed(); draw(); } });
  const closeAll = h('button', { type: 'button', class: 'btn small ghost', hidden: '', onclick: () => {
    for (const f of folders()) st.closed.add(lc(f));
    keepClosed(); draw();
  } });
  // Asks for a name or keyword, or where to move something, right above the list.
  const askBox = h('div', { class: 'askbox', hidden: '' });
  const exportButton = h('button', { type: 'button', class: 'btn small ghost', onclick: () => exportRules() });
  const importButton = h('button', { type: 'button', class: 'btn small ghost', onclick: () => file.click() });
  const templateButton = h('button', { type: 'button', class: 'btn small ghost', onclick: () => downloadTemplate() });
  const importBox = h('div', { class: 'importbox', hidden: '' });
  const historyButton = h('button', { type: 'button', class: 'btn small ghost', 'aria-expanded': 'false', onclick: () => toggleHistory() });
  const historyBox = h('div', { class: 'histbox', hidden: '' });
  const orderHint = h('p', { class: 'hint' });
  const ioPanel = h('div', { class: 'panel iopanel', hidden: '' });
  const showIo = (open) => { ioPanel.hidden = !open; o.ioButton.setAttribute('aria-expanded', String(open)); };
  ioPanel.append(h('div', { class: 'rtools' }, exportButton, importButton, templateButton, historyButton, file), importBox, historyBox);
  o.io.replaceChildren(msg, ioPanel); // an answer stands above what it is about
  o.ioButton.addEventListener('click', () => showIo(ioPanel.hidden));
  // Which source's alerts the list is for: rules for all sources are among them (monitoring only).
  const GONE = '!'; // rules whose source is missing
  const sourcePick = h('select', { id: 'rulesSource', onchange: () => { st.source = sourcePick.value; st.page = 0; draw(); } });
  const sourceLabel = h('label', { for: 'rulesSource' });
  const sourceBox = h('div', { class: 'sourcepick', hidden: '' }, sourceLabel, sourcePick);
  o.tools.replaceChildren(...(o.sources ? [sourceBox] : []), filter, orderHint, h('div', { class: 'rtools' }, count, openAll, closeAll),
    h('div', { class: 'rtools' }, shownOn, shownOff, shownTag, shownExport, deleteShown), askBox);
  // The list is built before the language is loaded: its texts are set with every load.
  const label = () => {
    sourceLabel.textContent = t('inbound_integration', 'Source');
    filter.placeholder = t('rules_filter', 'Filter: words or tag:keyword');
    filter.setAttribute('aria-label', filter.placeholder);
    exportButton.textContent = t('rules_export', 'Export');
    importButton.textContent = t('rules_import', 'Import…');
    templateButton.textContent = t('rules_ai_template', 'AI template');
    templateButton.title = t('rules_ai_template_hint', 'Schema, example and prompt for letting an AI assistant prepare rules to import');
    deleteShown.textContent = t('rules_delete_shown', 'Delete all shown');
    shownOn.textContent = t('rules_shown_on', 'Turn all shown on');
    shownOff.textContent = t('rules_shown_off', 'Turn all shown off');
    shownTag.textContent = t('rules_shown_tag', 'Keyword for all shown…');
    shownExport.textContent = t('rules_shown_export', 'Export all shown');
    openAll.textContent = t('rules_open_all', 'Open all');
    closeAll.textContent = t('rules_close_all', 'Close all');
    historyButton.textContent = t('rules_history', 'Earlier states…');
    orderHint.textContent = t('rules_order_hint', 'Checked from top to bottom. The first rule that fits applies.');
  };
  o.box.after(pager);

  const filtered = () => !!st.filter.trim() || !!st.source;
  const ofSource = (r) => !st.source || (st.source === GONE ? ruleSource.missing(r.source) : !r.source || r.source === st.source);
  // The choices follow the sources; without any there is nothing to choose.
  function drawSources() {
    const gone = st.rules.some((r) => ruleSource.missing(r.source)), some = sources.all();
    if (st.source === GONE ? !gone : st.source && !some.some((g) => g.id === st.source)) st.source = '';
    sourceBox.hidden = !some.length && !gone;
    ruleSource.options(sourcePick, st.source, gone ? [ruleSource.option(GONE, t('rule_source_gone', 'Source missing'))] : []);
  }
  const fits = (r) => {
    if (!ofSource(r)) return false;
    const words = st.filter.toLowerCase().split(/\s+/).filter(Boolean);
    if (!words.length) return true;
    const text = [o.text(r), ...(r.tags || [])].join(' ').toLowerCase();
    return words.every((w) => (w.startsWith('tag:') ? (r.tags || []).includes(w.slice(4)) : text.includes(w)));
  };
  const shown = () => st.rules.map((r, n) => [r, n]).filter(([r]) => fits(r));
  // Every change of the list ends the offer to undo the one before: that undo would throw it away.
  const set = (rules, never, base) => {
    if ((base || '') !== st.base) for (const b of msg.querySelectorAll('.undo')) b.remove();
    st.rules = rules; st.never = new Map((never || []).map((x) => [x.id, x])); st.base = base || '';
    draw();
    o.changed();
  };
  // "Never applies: rule 1 "Reception" comes first."
  const neverText = (x) => fill(t('rules_never', 'Never applies: rule {position} “{rule}” comes first.'), { position: x.by_position, rule: x.by_rule });
  // Shows a rule wherever it is: without the filter, on its page, marked for a moment.
  function jump(id) {
    const at = st.rules.findIndex((r) => r.id === id);
    if (at < 0) return;
    filter.value = st.filter = st.source = '';
    for (const f of prefixes(st.rules[at].folder)) st.closed.delete(lc(f));
    keepClosed();
    st.flash = id;
    o.show(id);
    st.page = Math.floor(Math.max(0, rows().findIndex((x) => x.rule && x.rule.id === id)) / RULES_PAGE); draw();
    const el = o.box.querySelector(`[data-rule="${CSS.escape(id)}"]`);
    if (!el) return;
    el.scrollIntoView({ block: 'center' });
    const focus = el.querySelector('.choose, button'); if (focus) focus.focus({ preventScroll: true });
    setTimeout(() => { st.flash = null; for (const e of o.box.querySelectorAll('.flash')) e.classList.remove('flash'); }, 2000);
  }
  // Puts the focus on a rule's entry, on its page.
  const focusRule = (id) => follow({ id }, 'row');
  // A rule's entry, with the warning when an earlier rule takes its place.
  function entry(r, n, row) {
    const el = o.draw(r, n, api_);
    el.dataset.rule = r.id;
    if (st.flash === r.id) el.classList.add('flash');
    if (row) { el.style.setProperty('--depth', row.depth); draggable(el, row); }
    if (o.sources && ruleSource.missing(r.source)) el.querySelector('.body').append(h('div', { class: 'never' },
      ruleSource.goneText(r.source) + '. ' + t('rule_source_gone_hint', 'The rule does not apply.')));
    const x = st.never.get(r.id);
    if (x) el.querySelector('.body').append(h('div', { class: 'never' }, neverText(x), ' ',
      h('button', { type: 'button', class: 'btn small ghost', onclick: () => jump(x.by_id) },
        fill(t('rules_never_show', 'Show rule {position}'), { position: x.by_position }))));
    return el;
  }
  const fail = (e) => { alertError(e); say(msg, e.message); };
  // Refused while the message line is not wholly in sight (far down the list): say it in a dialog.
  const failHere = (e) => {
    fail(e);
    const r = msg.getBoundingClientRect();
    if (e.status !== 401 && e.status !== 403 && e.status !== 409 && (r.top < 0 || r.bottom > innerHeight)) alert(e.message);
  };
  // A change that deleted or replaced rules: say so, with a button that puts the list back.
  const done = (text, snapshot) => {
    say(msg, text, true);
    if (snapshot != null) {
      const base = st.base;
      msg.append(' ', h('button', { type: 'button', class: 'btn small ghost undo', onclick: () => restore(snapshot, null, base) }, t('rules_undo', 'Undo')));
    }
    if (!historyBox.hidden) showHistory();
    msg.scrollIntoView({ block: 'nearest' });
  };

  // ---- folders ----
  // The server keeps the rules of a folder together, where its first rule is: the list read from
  // top to bottom is the tree fully opened, and the running number is a rule's place in both.
  function lc(f) { return (f || '').toLowerCase(); }
  const levels = (f) => (f ? f.split('/') : []);
  function within(f, of) { return !of || lc(f) === lc(of) || lc(f).startsWith(lc(of) + '/'); }
  const parentOf = (f) => f.slice(0, Math.max(0, f.lastIndexOf('/')));
  const nameOf = (f) => f.slice(f.lastIndexOf('/') + 1);
  const prefixes = (f) => levels(f).map((_, i, all) => all.slice(0, i + 1).join('/'));
  // Every folder, in the order of the tree.
  function folders() {
    const seen = new Map();
    for (const r of st.rules) for (const f of prefixes(r.folder)) if (!seen.has(lc(f))) seen.set(lc(f), f);
    return [...seen.values()];
  }
  const isClosed = (f) => prefixes(f).some((p) => st.closed.has(lc(p)));
  // The rules and folders directly in each folder, in order: for moving one place up or down.
  // key: 'r:<id>' or 'f:<folder in lower case>'; first: the id of the first rule it holds.
  function siblings() {
    const lists = new Map(); const at = new Map();
    const add = (parent, key, first) => {
      if (at.has(key)) return;
      const list = lists.get(lc(parent)) || []; lists.set(lc(parent), list);
      at.set(key, { list, i: list.length, parent }); list.push({ key, first });
    };
    for (const r of st.rules) {
      let parent = '';
      for (const f of prefixes(r.folder)) { add(parent, 'f:' + lc(f), r.id); parent = f; }
      add(r.folder || '', 'r:' + r.id, r.id);
    }
    return at;
  }
  // Rules per folder, its sub-folders included: how many, how many off, how many never apply.
  function folderStats() {
    const stats = new Map();
    st.rules.forEach((r, n) => {
      for (const f of prefixes(r.folder)) {
        const s = stats.get(lc(f)) || { rules: 0, off: 0, never: 0, ids: [], from: n + 1 };
        stats.set(lc(f), s);
        s.rules++; s.ids.push(r.id);
        if (!r.enabled) s.off++;
        if (st.never.has(r.id)) s.never++;
      }
    });
    return stats;
  }
  // The tree as rows from top to bottom. With a filter, the folders of the rules shown are open.
  function rows() {
    const filtering = filtered();
    const stats = folderStats();
    const out = [];
    let open = [];
    st.rules.forEach((r, n) => {
      if (filtering && !fits(r)) return;
      const ls = levels(r.folder);
      let same = 0;
      while (same < open.length && same < ls.length && lc(open[same]) === lc(ls[same])) same++;
      open = open.slice(0, same);
      for (let d = same; d < ls.length; d++) {
        open.push(ls[d]);
        const f = open.join('/');
        // A folder is shown unless one it is in is closed.
        if (filtering || !isClosed(parentOf(f))) out.push({ folder: f, depth: d, stat: stats.get(lc(f)) });
      }
      if (filtering || !isClosed(r.folder)) out.push({ rule: r, n, depth: ls.length });
    });
    return out;
  }

  // Moving: first ask the server what the list would be, and if rules would then never apply,
  // say which before anything is stored.
  async function arrange(form, focus) {
    try {
      const pre = await api('POST', o.base + '/arrange', { ...form, apply: false });
      const newly = pre.new_never || [];
      if (newly.length && !confirm(fill(t('rules_move_never_confirm', 'After this move, {count} rules would never apply:', newly.length), { count: newly.length })
        + '\n' + newly.slice(0, 10).map((x) => fill(t('rules_import_at', 'Rule {n}'), { n: x.position }) + ' (' + x.rule + '): ' + neverText(x)).join('\n')
        + '\n\n' + t('rules_move_anyway', 'Move it anyway?'))) return false;
      const d = await api('POST', o.base + '/arrange', { ...form, apply: true, base: pre.base });
      set(d.rules, d.never, d.base); say(msg, '');
      follow(form.ids ? { id: form.ids[0] } : { folder: form.into ? form.into + '/' + (form.name || nameOf(form.folder)) : (form.name || nameOf(form.folder)) }, focus);
      return true;
    } catch (e) {
      failHere(e);
      if (e.status === 409) { const text = msg.textContent; await load(); say(msg, text); }
      return false;
    }
  }
  const what = (x) => (x.folder != null ? { folder: x.folder } : { ids: [x.rule.id] });
  // After a move: show the page it is on now and keep the focus on it (or on its ↑ or ↓), so
  // Alt+↑, Alt+↓ and the buttons can be pressed again.
  function follow(key, focus) {
    const all = rows();
    const at = all.findIndex((x) => (key.id ? x.rule && x.rule.id === key.id : x.folder != null && lc(x.folder) === lc(key.folder)));
    if (at < 0) return;
    const page = Math.floor(at / RULES_PAGE);
    if (page !== st.page) { st.page = page; draw(); }
    const el = o.box.querySelector(key.id ? `[data-rule="${CSS.escape(key.id)}"]` : `[data-folder="${CSS.escape(all[at].folder)}"]`);
    if (!el || !focus) return;
    const b = focus !== 'row' && el.querySelector(`button[data-step="${focus}"]:not([disabled])`);
    (b || el.querySelector('.choose') || el).focus({ preventScroll: true });
    el.scrollIntoView({ block: 'nearest' });
  }
  // One place up or down among the rules and folders of the same folder.
  function step(x, by, focus) {
    const sib = siblings();
    const key = x.folder != null ? 'f:' + lc(x.folder) : 'r:' + x.rule.id;
    const me = sib.get(key);
    if (!me) return;
    const into = me.parent;
    if (by < 0) {
      const prev = me.list[me.i - 1];
      if (prev) arrange({ ...what(x), into, before: prev.first }, focus);
    } else {
      const after = me.list[me.i + 2];
      if (me.list[me.i + 1]) arrange({ ...what(x), into, before: after ? after.first : '' }, focus);
    }
  }
  function stepButtons(x) {
    const sib = siblings();
    const me = sib.get(x.folder != null ? 'f:' + lc(x.folder) : 'r:' + x.rule.id);
    const first = !me || me.i === 0; const last = !me || me.i === me.list.length - 1;
    const place = (by, dir, end, text) => h('button', { type: 'button', class: 'btn small ghost', title: by < 0 ? 'Alt+↑' : 'Alt+↓',
      'data-step': dir, disabled: end ? '' : null, onclick: () => step(x, by, x.rule ? dir : 'row') }, text);
    return [place(-1, 'up', first, '↑ ' + t('rule_up', 'Up')), place(1, 'down', last, '↓ ' + t('rule_down', 'Down')),
      h('button', { type: 'button', class: 'btn small ghost', onclick: () => askMove(x) }, t('rules_move_to', 'Move to…'))];
  }

  // A small form above the list; ok(value) returns true when done.
  function ask(title, field, okText, ok) {
    const close = () => { askBox.hidden = true; askBox.replaceChildren(); };
    const why = h('p', { class: 'msg bad', hidden: '' });
    const go = async () => {
      const r = await ok();
      if (r === true) close();
      else if (typeof r === 'string') { why.textContent = r; why.hidden = false; }
    };
    field.addEventListener('keydown', (ev) => { if (ev.key === 'Enter') { ev.preventDefault(); go(); } if (ev.key === 'Escape') close(); });
    askBox.replaceChildren(h('h3', {}, title), field, why,
      h('div', { class: 'rtools' }, h('button', { type: 'button', class: 'btn', onclick: go }, okText),
        h('button', { type: 'button', class: 'btn ghost', onclick: close }, t('cancel', 'Cancel'))));
    askBox.hidden = false;
    askBox.scrollIntoView({ block: 'nearest' });
    (field.querySelector('select, input') || field).focus();
  }
  function askMove(x) {
    const moving = x.folder;
    const options = folders().filter((f) => moving == null || !within(f, moving));
    const target = h('select', { id: 'moveTarget' }, h('option', { value: '' }, t('rules_folder_top', 'Top (no folder)')),
      ...options.map((f) => h('option', { value: f }, f.split('/').join(' / '))));
    if (x.rule) target.value = x.rule.folder || '';
    else target.value = parentOf(moving);
    const fresh = h('input', { id: 'moveNew', maxlength: '186', placeholder: t('rules_folder_new_ph', 'Name') });
    const where = h('select', { id: 'moveWhere' },
      h('option', { value: 'end' }, t('rules_move_end', 'At the end')), h('option', { value: 'start' }, t('rules_move_start', 'At the start')));
    const field = h('div', {},
      h('label', { for: 'moveTarget' }, t('rules_move_into', 'Into folder')), target,
      h('label', { for: 'moveNew' }, t('rules_folder_new', 'Or a new folder in it (optional)')), fresh,
      h('label', { for: 'moveWhere' }, t('rules_move_where', 'Where in the folder')), where,
      h('p', { class: 'hint' }, t('rules_move_hint', 'The order of the list, from top to bottom, decides which rule applies.')));
    const label = x.rule ? o.name(x.rule) : nameOf(moving);
    ask(fill(t('rules_move_title', 'Move “{name}”'), { name: label }), field, t('rules_move', 'Move'), async () => {
      const name = fresh.value.trim();
      const into = name ? (target.value ? target.value + '/' + name : name) : target.value;
      // At the start: in front of the first rule in it (the server skips what moves itself).
      const first = where.value === 'start' ? st.rules.find((r) => within(r.folder, into)) : null;
      return arrange({ ...what(x), into, before: first ? first.id : '' }, 'row');
    });
  }
  function askRename(f) {
    const input = h('input', { id: 'folderName', maxlength: '60', value: nameOf(f) });
    ask(fill(t('rules_folder_rename_title', 'Rename folder “{name}”'), { name: nameOf(f) }), h('div', {},
      h('label', { for: 'folderName' }, t('name', 'Name')), input), t('save', 'Save'), async () => {
      const name = input.value.trim();
      if (!name) return false;
      if (name.includes('/')) return t('err_folder_name', 'A folder name can have at most 60 characters and no /');
      const into = parentOf(f); const merged = into ? into + '/' + name : name;
      if (lc(merged) !== lc(f) && folders().some((g) => lc(g) === lc(merged))
        && !confirm(fill(t('rules_folder_merge_confirm', 'There is a folder “{name}” already. Put both together? Their rules then stand together where the upper of the two folders is, so some rules can come before others.'), { name: merged }))) return false;
      return arrange({ folder: f, into, name, keep: true }, 'row');
    });
  }
  function askTag(ids) {
    const input = h('input', { id: 'bulkTag', maxlength: '40', placeholder: 'standort-nord' });
    ask(fill(t('rules_tag_title', 'Keyword for {count} rules', ids.length), { count: ids.length }), h('div', {},
      h('label', { for: 'bulkTag' }, t('rules_tag', 'Keyword')), input), t('rules_tag_add', 'Add'), async () => {
      if (!input.value.trim()) return false;
      return bulk(ids, 'tag', input.value.trim());
    });
  }
  // Switches rules on or off, or gives them a keyword; the list before can be put back.
  async function bulk(ids, action, tag) {
    if (!ids.length) return false;
    try {
      const d = await api('POST', o.base + '/bulk', { ids, action, tag });
      set(d.rules, d.never, d.base);
      done(fill(t('rules_bulk_done', '{count} rules changed.', d.changed), { count: d.changed }), d.changed ? d.snapshot : null);
      return true;
    } catch (e) { failHere(e); return false; }
  }
  async function removeIds(ids, question) {
    if (!ids.length || !confirm(question)) return;
    try {
      const d = await api('POST', o.base + '/delete', { ids });
      if (ids.includes(o.editing())) o.reset();
      set(d.rules, d.never, d.base); done(fill(t('rules_deleted', '{count} rules deleted.', d.deleted), { count: d.deleted }), d.snapshot);
    } catch (e) { fail(e); }
  }

  // Dragging a rule or a folder: onto a rule puts it in front of it, onto the upper half of a
  // folder in front of the folder, onto the lower half at the end of the folder.
  let dragging = null; let dragSource = null;
  function draggable(el, x) {
    el.draggable = true;
    el.addEventListener('dragstart', (ev) => {
      dragging = x; dragSource = el; el.classList.add('dragging');
      ev.dataTransfer.effectAllowed = 'move';
      ev.dataTransfer.setData('text/plain', x.folder != null ? x.folder : o.name(x.rule));
      o.box.classList.add('dragmode');
    });
    el.addEventListener('dragend', endDrag);
    const target = (ev) => {
      if (x.rule) return { into: x.rule.folder || '', before: x.rule.id, cls: 'drop-before' };
      const r = el.getBoundingClientRect();
      return ev.clientY < r.top + r.height / 2
        ? { into: parentOf(x.folder), before: x.stat.ids[0], cls: 'drop-before' }
        : { into: x.folder, before: '', cls: 'drop-into' };
    };
    el.addEventListener('dragover', (ev) => {
      if (!dragging) return;
      ev.preventDefault(); ev.dataTransfer.dropEffect = 'move';
      clearDrop(); el.classList.add(target(ev).cls);
    });
    el.addEventListener('dragleave', () => el.classList.remove('drop-before', 'drop-into'));
    el.addEventListener('drop', (ev) => {
      ev.preventDefault();
      const from = dragging; const to = target(ev);
      clearDrop(); dragging = null;
      if (!from || (from.rule && x.rule && from.rule.id === x.rule.id)) return;
      arrange({ ...what(from), into: to.into, before: to.before }, 'row');
    });
    // Alt+↑ and Alt+↓ move it with the keyboard.
    el.addEventListener('keydown', (ev) => {
      if (!ev.altKey || (ev.key !== 'ArrowUp' && ev.key !== 'ArrowDown')) return;
      ev.preventDefault(); ev.stopPropagation(); step(x, ev.key === 'ArrowUp' ? -1 : 1, 'row');
    });
  }
  // The row dragged can be gone (the page was turned while dragging): then its dragend never comes.
  function endDrag() {
    dragging = null; o.box.classList.remove('dragmode'); clearDrop();
    for (const e of o.box.querySelectorAll('.dragging')) e.classList.remove('dragging');
  }
  document.addEventListener('mousemove', () => { if (dragging && !dragSource.isConnected) endDrag(); });
  // While dragging, resting on ‹ or › turns the page: a rule can go to any page.
  let turning = null;
  function turnOnDrag(button, by) {
    button.addEventListener('dragover', (ev) => {
      if (!dragging) return;
      ev.preventDefault(); ev.dataTransfer.dropEffect = 'move';
      if (!turning) turning = setTimeout(() => { turning = null; st.page = Math.max(0, st.page + by); draw(); }, 600);
    });
    button.addEventListener('dragleave', () => { clearTimeout(turning); turning = null; });
    return button;
  }
  const clearDrop = () => { for (const e of o.box.querySelectorAll('.drop-before, .drop-into')) e.classList.remove('drop-before', 'drop-into'); };
  // While dragging, wide bars above and below the rows turn the page when held there: a rule can
  // go to any page (the small ‹ and › take no drop in every browser).
  function turnZone(by) {
    const zone = h('div', { class: 'dropturn' });
    zone.addEventListener('dragover', (ev) => {
      if (!dragging) return;
      ev.preventDefault(); ev.dataTransfer.dropEffect = 'move'; zone.classList.add('drop-before');
      if (!turning) turning = setTimeout(() => { turning = null; st.page = Math.max(0, st.page + by); draw(); }, 600);
    });
    zone.addEventListener('dragleave', () => { zone.classList.remove('drop-before'); clearTimeout(turning); turning = null; });
    zone.addEventListener('drop', (ev) => ev.preventDefault());
    return zone;
  }
  const prevZone = turnZone(-1); const nextZone = turnZone(1);
  // Near the top or bottom of the window while dragging, the page scrolls along.
  document.addEventListener('dragover', (ev) => {
    if (!dragging) return;
    const edge = 90;
    // The list scrolls in itself, unless it has the whole page.
    if (o.box.scrollHeight > o.box.clientHeight) {
      const b = o.box.getBoundingClientRect(), near = 45;
      if (ev.clientX < b.left || ev.clientX > b.right) return;
      if (ev.clientY < b.top + near) o.box.scrollBy(0, -Math.ceil((b.top + near - ev.clientY) / 3));
      else if (ev.clientY > b.bottom - near) o.box.scrollBy(0, Math.ceil((ev.clientY - b.bottom + near) / 3));
      return;
    }
    if (ev.clientY < edge) scrollBy(0, -Math.ceil((edge - ev.clientY) / 3));
    else if (ev.clientY > innerHeight - edge) scrollBy(0, Math.ceil((ev.clientY - innerHeight + edge) / 3));
  });
  // Dropped below the last row: to the end of the list, out of any folder.
  const endZone = h('div', { class: 'dropend' });
  endZone.addEventListener('dragover', (ev) => { if (dragging) { ev.preventDefault(); endZone.classList.add('drop-before'); } });
  endZone.addEventListener('dragleave', () => endZone.classList.remove('drop-before'));
  endZone.addEventListener('drop', (ev) => {
    ev.preventDefault(); endZone.classList.remove('drop-before');
    const from = dragging; dragging = null;
    if (from) arrange({ ...what(from), into: '', before: '' }, 'row');
  });

  // The list cuts off what sticks out of it: its menus are placed on the window, above or below their button.
  function placeMenu(menu) {
    const items = menu.querySelector('.menu-items'), b = menu.getBoundingClientRect(), m = items.getBoundingClientRect();
    items.style.left = Math.max(8, b.right - m.width) + 'px';
    items.style.top = Math.max(8, b.bottom + 4 + m.height > innerHeight ? b.top - 4 - m.height : b.bottom + 4) + 'px';
  }
  for (const what of [window, o.box]) what.addEventListener('scroll', () => {
    const open = o.box.querySelector('details.menu[open]'); if (open) placeMenu(open);
  });

  function folderRow(x) {
    const s = x.stat;
    const closed = !filtered() && st.closed.has(lc(x.folder));
    const info = [fill(t('rules_folder_count', '{count} rules', s.rules), { count: s.rules })];
    if (s.off) info.push(fill(t('rules_folder_off', '{count} off', s.off), { count: s.off }));
    const allOff = s.off === s.rules;
    const button = (attrs, text) => h('button', { type: 'button', class: 'btn small ghost', ...attrs }, text);
    const el = h('div', { class: 'item folder' + (allOff ? ' done' : ''), style: '--depth:' + x.depth, tabindex: '0', 'data-folder': x.folder },
      h('div', { class: 'body' },
        h('strong', {},
          h('button', { type: 'button', class: 'fold', 'aria-expanded': String(!closed),
            'aria-label': fill(t(closed ? 'rules_folder_open' : 'rules_folder_close', closed ? 'Open folder {name}' : 'Close folder {name}'), { name: nameOf(x.folder) }),
            onclick: () => { if (closed) st.closed.delete(lc(x.folder)); else st.closed.add(lc(x.folder)); keepClosed(); draw(); } },
          h('span', { class: 'caret', 'aria-hidden': 'true' }, closed ? '▸' : '▾'), ' ', nameOf(x.folder))),
        h('div', { class: 'meta' }, h('span', {}, (s.rules === 1 ? fill(t('rules_import_at', 'Rule {n}'), { n: s.from })
          : fill(t('rules_folder_places', 'Rules {from}–{to}'), { from: s.from, to: s.from + s.rules - 1 })) + ' · ' + info.join(' · ')),
          s.never ? h('span', { class: 'never-count' }, fill(t('rules_folder_never', '{count} never apply', s.never), { count: s.never })) : null)),
      h('div', { class: 'acts' },
        // What applies to all rules of the folder, in a menu: the row stays readable when narrow.
        h('details', { class: 'menu', ontoggle: (ev) => { if (ev.target.open) placeMenu(ev.target); } }, h('summary', { class: 'btn small ghost' }, t('rules_folder_menu', 'Folder'), ' ▾'),
          h('div', { class: 'menu-items', onclick: (ev) => { ev.currentTarget.closest('details').open = false; } },
            ...stepButtons(x),
            s.off ? button({ onclick: () => bulk(s.ids, 'on') }, t('rules_folder_on', 'Turn all on')) : null,
            allOff ? null : button({ onclick: () => bulk(s.ids, 'off') }, t('rules_folder_off_all', 'Turn all off')),
            button({ onclick: () => askTag(s.ids) }, t('rules_shown_tag_short', 'Keyword…')),
            button({ onclick: () => exportIds(s.ids) }, t('rules_export', 'Export')),
            button({ onclick: () => askRename(x.folder) }, t('rules_folder_rename', 'Rename…')),
            h('button', { type: 'button', class: 'btn small danger', onclick: () => removeIds(s.ids,
              fill(t('rules_folder_delete_confirm', 'Delete folder “{name}” with its {count} rules?', s.rules), { name: nameOf(x.folder), count: s.rules })) },
            t('delete', 'Delete'))))));
    draggable(el, x);
    return el;
  }

  function draw() {
    if (o.sources) drawSources();
    const list = shown();
    const all = rows();
    const pages = Math.max(1, Math.ceil(all.length / RULES_PAGE));
    st.page = Math.min(st.page, pages - 1);
    const part = all.slice(st.page * RULES_PAGE, (st.page + 1) * RULES_PAGE);
    o.box.replaceChildren(...(part.length ? part.map((x) => (x.rule ? entry(x.rule, x.n, x) : folderRow(x))) : [h('div', { class: 'empty' },
      st.rules.length ? t('rules_none_fit', 'No rule fits the filter.') : o.empty())]), ...(part.length ? [st.page < pages - 1 ? nextZone : endZone] : []));
    if (st.page > 0 && part.length) o.box.prepend(prevZone);
    prevZone.textContent = '‹ ' + t('rules_drag_prev', 'Hold here: previous page');
    nextZone.textContent = t('rules_drag_next', 'Hold here: next page') + ' ›';
    count.textContent = filtered()
      ? fill(t('rules_count_filtered', 'Rules shown: {shown} of {total}'), { shown: list.length, total: st.rules.length })
      : fill(t('rules_count', 'Rules: {total} of at most {max}'), { total: st.rules.length, max: st.max });
    deleteShown.hidden = !st.filter.trim() || !list.length; // a folder has its own menu for this
    for (const b of [shownOn, shownOff, shownTag, shownExport]) b.hidden = deleteShown.hidden;
    const anyFolder = st.rules.some((r) => r.folder);
    openAll.hidden = closeAll.hidden = !anyFolder || filtered();
    if (o.folderList) $(o.folderList).replaceChildren(...folders().map((f) => h('option', { value: f })));
    pager.replaceChildren(...(pages > 1 ? [
      turnOnDrag(h('button', { type: 'button', class: 'btn small ghost', disabled: st.page === 0 ? '' : null, onclick: () => { st.page--; draw(); } }, '‹'), -1),
      h('span', { class: 'hint' }, fill(t('rules_page', 'Page {page} of {pages}'), { page: st.page + 1, pages })),
      turnOnDrag(h('button', { type: 'button', class: 'btn small ghost', disabled: st.page >= pages - 1 ? '' : null, onclick: () => { st.page++; draw(); } }, '›'), 1),
    ] : []));
  }

  async function load() {
    label();
    // After a change of language, open parts were built in the old one: close or rebuild them.
    if (st.lang !== null && st.lang !== meta.language) {
      importBox.hidden = true; importBox.replaceChildren(); say(msg, '');
    }
    st.lang = meta.language;
    try { const d = await api('GET', o.base); st.max = d.max || st.max; if (o.sources) ruleSource.loaded(d); set(d.rules, d.never, d.base); } catch (e) { alertError(e); }
    if (!historyBox.hidden) showHistory();
  }
  // Returns the rule's id, and a warning when it never applies (it is saved all the same).
  async function store(rule) {
    const d = rule.id ? await api('PUT', o.base + '/' + encodeURIComponent(rule.id), rule) : await api('POST', o.base, rule);
    set(d.rules, d.never, d.base);
    const x = st.never.get(d.id);
    return { id: d.id, warning: x ? neverText(x) : '' };
  }
  function removeShown() {
    const ids = shownIds();
    return removeIds(ids, fill(t('rules_delete_shown_confirm', 'Delete {count} rules? This cannot be undone.', ids.length), { count: ids.length }));
  }

  // Earlier states of the list: the server keeps the list before every import and deletion.
  const triggers = () => ({
    import: t('rules_trigger_import', 'before an import'),
    delete: t('rules_trigger_delete', 'before a rule was deleted'),
    delete_shown: t('rules_trigger_delete_shown', 'before “Delete all shown”'),
    replace: t('rules_trigger_replace', 'before the list was replaced via the API'),
    restore: t('rules_trigger_restore', 'before an earlier state was restored'),
    bulk: t('rules_trigger_bulk', 'before several rules were changed at once'),
  });
  // base: from the Undo of a message; the server refuses when the list changed since.
  async function restore(id, ask, base) {
    if (ask && !confirm(fill(t('rules_restore_confirm', 'Restore this state with {count} rules? The current list is kept as an earlier state first.', ask.count), ask))) return;
    try {
      const d = await api('POST', o.base + '/snapshots/' + id + '/restore', base ? { base } : undefined);
      if (!d.restored) { restoreRefused(d); return msg.scrollIntoView({ block: 'nearest' }); }
      o.reset(); set(d.rules, d.never, d.base);
      done(fill(t('rules_restored', 'Earlier state restored: {count} rules.', d.rules.length), { count: d.rules.length }), d.snapshot);
    } catch (e) {
      fail(e);
      // The list changed since: show it as it is now (the message stays).
      if (e.status === 409) { const text = msg.textContent; await load(); say(msg, text); }
    }
  }
  // The state names something that is gone since: say what, and that nothing changed.
  function restoreRefused(d) {
    const gone = d.missing_teams || [];
    say(msg, gone.length
      ? fill(t('rules_restore_teams_gone', 'This state names notification groups that no longer exist: {teams}. Create them again under “Notification groups”, then restore the state. Nothing was changed.', gone.length), { teams: gone.join(', ') })
      : fill(t('rules_restore_problems', 'This state cannot be restored as it is: {count} rules no longer fit. Nothing was changed.', d.problems.length), { count: d.problems.length }));
    msg.append(h('ul', { class: 'problems' }, ...d.problems.slice(0, 20).map((p) => h('li', {},
      fill(t('rules_import_at', 'Rule {n}'), { n: p.index + 1 }) + (p.rule ? ' (' + p.rule + ')' : '') + ': ', translateError(p.error)))));
  }
  async function showHistory() {
    try {
      const d = await api('GET', o.base + '/snapshots');
      const names = triggers();
      historyBox.replaceChildren(
        h('h3', {}, t('rules_history_title', 'Earlier states of this list')),
        h('p', { class: 'hint' }, fill(t('rules_history_hint', 'Before every import and every deletion the list is saved. The last {count} states are kept.', d.kept), { count: d.kept })),
        d.snapshots.length ? h('ul', { class: 'snapshots' }, ...d.snapshots.map((s) => h('li', {},
          h('span', {}, h('strong', {}, when(s.created_at)), ' · ', names[s.trigger] || s.trigger, ' · ',
            fill(t('rules_history_count', '{count} rules', s.count), { count: s.count }), ' · ',
            s.actor === 'api' ? t('actor_api', 'API') : s.actor),
          h('button', { type: 'button', class: 'btn small ghost', onclick: () => restore(s.id, { count: s.count }) }, t('rules_restore', 'Restore')))))
          : h('p', { class: 'empty' }, t('rules_history_none', 'No earlier states yet.')),
        h('div', { class: 'rtools' }, h('button', { type: 'button', class: 'btn ghost', onclick: () => toggleHistory() }, t('rules_history_close', 'Close'))));
    } catch (e) { fail(e); }
  }
  async function toggleHistory() {
    const open = historyBox.hidden;
    historyBox.hidden = !open;
    historyButton.setAttribute('aria-expanded', String(open));
    if (open) await showHistory(); else historyBox.replaceChildren();
  }
  const exportRules = () => fetchFile(o.base + '/export', 'rules.json').catch(fail);
  // Only these rules (a folder, or what a filter shows), with their folders.
  const exportIds = (ids) => fetchFile(o.base + '/export', 'rules.json', { ids }).catch(fail);
  // The AI template in the language of the page (German or English).
  const downloadTemplate = () => fetchFile(o.base + '/ai-template?lang=' + encodeURIComponent(meta.language || 'en'), 'ai-template.zip').catch(fail);
  // A value of a rule as the import preview shows it.
  const sourceText = (f, v) => (o.sources && f.field === 'source' ? ruleSource.label(v || '') : valueText(v));
  const valueText = (v) => (v == null || v === '' || (Array.isArray(v) && !v.length) ? '–' : typeof v === 'string' ? v : JSON.stringify(v));

  // Import: read the file here, let the server check it, store only after "Apply".
  let parsed = null;
  async function pick() {
    const f = file.files[0];
    file.value = '';
    if (!f) return;
    showIo(true);
    try { parsed = JSON.parse(await f.text()); } catch (e) {
      say(msg, t('rules_import_not_json', 'The file is not valid JSON:') + ' ' + e.message); return;
    }
    // Syncing updates what the file names and deletes nothing unless asked, so it comes first;
    // replacing asks before it deletes.
    const mode = h('select', { onchange: () => check() },
      h('option', { value: 'sync' }, t('rules_import_sync', 'Update existing rules, add new ones at the end')),
      h('option', { value: 'append' }, t('rules_import_append', 'Add after the existing rules')),
      h('option', { value: 'replace' }, t('rules_import_replace', 'Replace all rules')));
    const deleteMissing = h('input', { type: 'checkbox', onchange: () => check() });
    const deleteRow = h('label', { class: 'check' }, deleteMissing, h('span', {}, t('rules_import_delete_missing', 'Also delete rules that are not in the file')));
    // The state of the list the preview was made for: if it changed, nothing is stored.
    let base = '';
    const tag = h('input', { maxlength: '40', value: 'import-' + today(), onchange: () => check() });
    const result = h('div', { role: 'status' });
    const apply = h('button', { type: 'button', class: 'btn', disabled: '', onclick: () => check(true) }, t('rules_import_apply', 'Apply'));
    // Closing also takes away what was said about this preview (e.g. that it was made again).
    const close = () => { importBox.hidden = true; importBox.replaceChildren(); parsed = null; say(msg, ''); };
    importBox.replaceChildren(
      h('h3', {}, fill(t('rules_import_title', 'Import “{file}”'), { file: f.name })),
      h('label', {}, t('rules_import_mode', 'What happens with the existing rules')), mode, deleteRow,
      h('label', {}, t('rules_import_tag', 'Keyword for every imported rule (optional)')), tag,
      h('p', { class: 'hint' }, t('rules_import_tag_hint', 'With it you find the imported rules again with tag:keyword, and can delete them all at once.')),
      result,
      h('div', { class: 'rtools' }, apply, h('button', { type: 'button', class: 'btn ghost', onclick: close }, t('cancel', 'Cancel'))));
    importBox.hidden = false;
    say(msg, '');

    async function check(store) {
      const gone = st.rules.length;
      if (store && mode.value === 'replace' && gone
        && !confirm(fill(t('rules_import_replace_confirm', 'Replace all rules? {count} existing rules will be deleted.', gone), { count: gone }))) return;
      apply.disabled = true;
      const sync = mode.value === 'sync';
      deleteRow.hidden = !sync;
      try {
        const d = await api('POST', o.base + '/import', { file: parsed, mode: mode.value, tag: tag.value.trim(),
          delete_missing: sync && deleteMissing.checked, base: store ? base : '', apply: !!store });
        const counts = { new: d.new, changed: (d.changed || []).length, unchanged: d.unchanged,
          gone: d.delete_missing ? d.missing.length : 0, after: d.after };
        if (d.applied) {
          close(); o.reset(); await load();
          return done(sync ? fill(t('rules_synced', '{new} new, {changed} changed, {gone} dropped. Rules in total: {after}.'), counts)
            : fill(t('rules_imported', '{count} rules imported. Rules in total: {after}.', d.total), { count: d.total, after: d.after }), d.snapshot);
        }
        base = d.base;
        const nothing = d.total === 0 && d.after === d.before;
        const summary = fill(t('rules_import_summary', 'Rules in the file: {total}. After the import: {after} (now {before}).'), d);
        // With sync: what each rule of the list gets, and which rules the file does not name.
        const details = sync ? [
          h('p', {}, fill(t('rules_import_sync_summary', '{new} new, {changed} changed, {unchanged} unchanged, {gone} dropped'), counts)),
          d.changed.length ? h('details', { class: 'changes' }, h('summary', {}, t('rules_import_changes', 'What changes')),
            h('ul', {}, ...d.changed.slice(0, 200).map((c) => h('li', {},
              fill(t('rules_import_at', 'Rule {n}'), { n: c.index + 1 }) + ' (' + c.rule + ')',
              h('ul', {}, ...c.fields.map((f) => h('li', {}, h('code', {}, f.field), ': ', sourceText(f, f.old), ' → ', sourceText(f, f.new)))))))) : null,
          d.missing.length ? h('details', { class: 'changes' }, h('summary', {}, t('rules_import_missing', 'Not in the file:') + ' ' + d.missing.length),
            h('ul', {}, ...d.missing.slice(0, 200).map((m) => h('li', {}, m)))) : null,
        ].filter(Boolean) : [];
        // Rules that would never apply after the import: a warning, it blocks nothing.
        const never = (d.never || []).length ? [h('details', { class: 'changes never-list' },
          h('summary', {}, fill(t('rules_import_never', '{count} rules would never apply', d.never.length), { count: d.never.length })),
          h('ul', {}, ...d.never.slice(0, 200).map((x) => h('li', {},
            fill(t('rules_import_at', 'Rule {n}'), { n: x.position }) + ' (' + x.rule + '): ' + neverText(x)))))] : [];
        result.replaceChildren(h('p', {}, summary), ...details, ...never, ...(d.problems.length ? [
          h('p', { class: 'msg bad' }, fill(t('rules_import_problems', '{count} problems: nothing is stored until the file is fixed.', d.problems.length), { count: d.problems.length })),
          h('ul', { class: 'problems' }, ...d.problems.slice(0, 200).map((p) => h('li', {},
            p.index == null ? '' : fill(t('rules_import_at', 'Rule {n}'), { n: p.index + 1 }) + (p.rule ? ' (' + p.rule + ')' : '') + ': ',
            translateError(p.error)))),
          d.problems.length > 200 ? h('p', { class: 'hint' }, fill(t('rules_import_more', 'and {count} more'), { count: d.problems.length - 200 })) : null,
        ].filter(Boolean) : [nothing ? h('p', { class: 'msg bad' }, t('rules_import_empty', 'The file holds no rules: importing it would change nothing.'))
          : h('p', { class: 'msg good' }, t('rules_import_ok', 'No problems found. Apply stores the rules.'),
            d.after === 0 && d.before > 0 ? ' ' + t('rules_import_emptied', 'After the import the list is empty.') : '')]));
        apply.disabled = d.problems.length > 0 || nothing;
      } catch (e) {
        // The list changed since the preview: show the new preview and say why.
        if (e.status === 409) { await load(); await check(); return say(msg, e.message); }
        result.replaceChildren(); fail(e);
      }
    }
    check();
  }

  async function removeRule(r) {
    if (!confirm(fill(t('rule_delete_confirm', 'Delete rule {n} “{rule}”?'), { n: st.rules.indexOf(r) + 1, rule: o.name(r) }))) return false;
    try {
      const d = await api('DELETE', o.base + '/' + encodeURIComponent(r.id));
      if (o.editing() === r.id) o.reset();
      set(d.rules, d.never, d.base); done(t('rule_deleted', 'Rule deleted.'), d.snapshot);
      return true;
    } catch (e) { fail(e); return false; }
  }

  // What a rule's own entry uses.
  const api_ = {
    moveButtons: (r, n) => stepButtons({ rule: r, n }),
    // A keyword filters the list by it.
    tagChips: (r) => ((r.tags || []).length ? h('span', { class: 'tags' }, ...r.tags.map((tag) =>
      h('button', { type: 'button', class: 'chip tag', 'aria-label': fill(t('rules_filter_tag', 'Show rules with the keyword {tag}'), { tag }),
        title: fill(t('rules_filter_tag', 'Show rules with the keyword {tag}'), { tag }),
        onclick: () => { filter.value = st.filter = 'tag:' + tag; st.page = 0; draw(); } }, tag))) : null),
  };
  // Narrowed to a source, and the first rule for it (or for all) opened beside the list.
  function only(source) {
    filter.value = st.filter = ''; st.source = source; st.page = 0;
    const list = shown(), first = list.find(([r]) => r.source) || list[0];
    if (first) o.show(first[0].id);
    draw();
  }
  // A rule just saved is to be seen, whatever source it is for.
  const reveal = (id) => { const r = st.rules.find((x) => x.id === id); if (r && !ofSource(r)) { st.source = ''; draw(); } };
  return { load, store, jump, only, reveal, source: () => (st.source === GONE ? '' : st.source), redraw: draw, focus: focusRule, remove: removeRule, find: (id) => st.rules.find((r) => r.id === id), all: () => st.rules, folders };
}

// The editor beside a rule list. Without a choice the first rule is shown; id: the rule open, null for a new one.
// REST: the last row of the list, for what no rule fits, opened like a rule (the silent alarm).
const REST = 'rest';
const sameRow = (a, b) => JSON.stringify(a) === b;
function ruleDesk(o) {
  // o: { desk, list(), msg, draft(id) the name in drafts, fill(rule or null), bar(), read() the rule as entered, first field;
  //      rest() what stands in the last row, restRow, saveRest(); edit(), make(), gone(): other words than those for a rule }
  let id = null, shown = ''; // shown: the rule as it was filled in
  let fresh = false; // a new one is being written
  const desk = $(o.desk), toList = desk.querySelector('.tolist');
  const find = (x) => (x === REST ? o.rest() : o.list().find(x));
  const changed = () => drafts.changed(o.draft(id));
  // In half a window the editor takes the place of the list.
  const listHidden = () => getComputedStyle(toList).display !== 'none';
  const focus = () => (id === REST ? $(o.restRow).focus() : o.list().focus(id));
  function fill(r) {
    id = r ? r.id : null; shown = r ? JSON.stringify(r) : '';
    say(o.msg, '');
    o.fill(r);
    drafts.mark(o.draft(id));
    o.bar();
  }
  // Opens a rule, or an empty one (null), whatever is in the form.
  function start(r) {
    fresh = !r; fill(r);
    desk.classList.add('open');
    o.list().redraw();
  }
  // The same, but asks first. False when somebody chose to keep what is not saved.
  function open(r) {
    if (!drafts.mayDrop(o.draft(id))) return false;
    start(r);
    return true;
  }
  // A click in the list.
  function choose(r) {
    if (r.id !== id && !open(r)) return;
    desk.classList.add('open');
    if (!listHidden()) return focus();
    toList.focus({ preventScroll: true }); desk.scrollIntoView({ block: 'start' });
  }
  function back() {
    desk.classList.remove('open');
    if (id && listHidden()) focus();
  }
  function reset() { if (id !== REST) { fresh = false; fill(null); } }
  // The list changed, here or by somebody else: the editor follows, but never over what is being written.
  function follow() {
    const r = id && find(id);
    if (r) {
      if (changed()) return;
      if (!sameRow(r, shown)) fill(r); else if (o.again) o.again(); // its place may be another one
      return;
    }
    if (id && changed()) {
      // Deleted meanwhile: what was written becomes a new rule.
      id = null; fresh = true; o.bar();
      return say(o.msg, o.gone ? o.gone() : t('rule_gone', 'This rule has been deleted meanwhile. Your entries are still here: “Create” saves them as a new rule.'));
    }
    if (fresh || changed()) return;
    fill(o.list().all()[0] || (o.rest ? o.rest() : null));
    if (id) o.list().redraw();
  }
  async function submit(ev) {
    ev.preventDefault();
    if (id && !changed()) return;
    try {
      const d = id === REST ? await o.saveRest() : await o.list().store({ id: id || '', ...o.read() });
      fresh = false; fill(find(d.id));
      o.list().reveal(d.id);
      o.list().redraw();
      say(o.msg, d.warning ? t('saved', 'Saved.') + ' ' + d.warning : t('saved', 'Saved.'), !d.warning);
    } catch (e) {
      say(o.msg, e.message);
      if (e.status === 404) o.list().load(); // gone meanwhile: follow says so
    }
  }
  function cancel() {
    if (id) return fill(find(id));
    reset(); follow(); back();
  }
  // Heading and the bar at the bottom, after every change in the form.
  function bar({ heading, save, cancel: no, remove }) {
    const now = changed(), saved = !!id && !now;
    $(heading).textContent = id === REST ? t('alarm_rest', 'For everyone else') : id ? (o.edit ? o.edit() : t('rule_edit', 'Change rule')) : o.make ? o.make() : t('rule_new', 'New rule');
    $(save).textContent = saved ? t('all_saved', 'Everything saved') : id ? t('save', 'Save') : t('create', 'Create');
    $(save).setAttribute('aria-disabled', String(saved)); // not disabled: it would lose the focus
    $(no).hidden = !now && !fresh;
    $(remove).hidden = !id || id === REST;
  }
  toList.addEventListener('click', back);
  $(o.newButton).addEventListener('click', () => { if (!open(null)) return; if (listHidden()) desk.scrollIntoView({ block: 'start' }); $(o.field).focus(); });
  return { id: () => id, start, choose, reset, follow, submit, cancel, bar, refill: () => { shown = ''; },
    remove: async () => { const r = o.list().find(id); if (r && await o.list().remove(r)) desk.classList.remove('open'); },
    // Opened from a link in the list; another rule being changed stays open.
    show: (x) => { if (x !== id && !changed()) { fresh = false; fill(find(x)); } if (x === id) desk.classList.add('open'); } };
}
let monitoringDesk, alarmDesk, teamDesk;

// A rule in its list; the one open in the editor has the buttons to move it.
function ruleRow(desk, r, n, list, { look, name, detail }) {
  const on = r.enabled !== false, chosen = r.id === desk.id(), choose = () => desk.choose(r);
  return h('div', { class: 'item ' + (look || '') + (on ? '' : ' done') + (chosen ? ' chosen' : '') },
    h('div', { class: 'body' },
      // No <button>: browsers start no drag on one.
      h('div', { class: 'choose', role: 'button', tabindex: '0', 'aria-pressed': String(chosen), onclick: choose,
        onkeydown: (ev) => { if ((ev.key === 'Enter' || ev.key === ' ') && !ev.altKey) { ev.preventDefault(); choose(); } } },
      h('strong', {}, (n + 1) + '. ', name),
      on ? null : h('span', { class: 'chip' }, t('alarm_rule_is_off', 'off')),
      h('div', { class: 'meta' }, ...detail)),
      list.tagChips(r)),
    chosen ? h('div', { class: 'acts' }, ...list.moveButtons(r, n)) : null);
}

// Rules for monitoring events: the first whose pattern fits decides text, severity and recipients.
// Title and message are templates: {host} and the like are filled in per event.
const drawMonitoringRule = (r, n, list) => ruleRow(monitoringDesk, r, n, list, { look: r.severity, name: r.name ? h('span', {}, r.name) : h('span', { 'data-template': '' }, r.title),
  detail: [h('code', {}, r.pattern), r.source && !ruleSource.missing(r.source) ? h('span', { class: 'src' }, ruleSource.name(r.source)) : null, h('span', {}, '→ ' + labelList(r.targets))] });

// Fills the editor; null: an empty rule.
function fillRule(r) {
  $('ruleForm').reset(); pickers.rule.clear();
  // Coming from a source, a new rule is for it and goes into the folder with its name.
  const from = monitoringRules.source();
  ruleSource.options($('rSource'), r ? r.source || '' : from);
  if (r) {
    $('rName').value = r.name || ''; $('rPattern').value = r.pattern; $('rTitle').value = r.title; $('rMessage').value = r.message;
    $('rSeverity').value = r.severity || ''; $('rTags').value = (r.tags || []).join(' '); $('rFolder').value = r.folder || '';
    $('rEnabled').checked = r.enabled !== false;
    pickers.rule.set(r.targets);
  } else $('rFolder').value = from ? folderName(ruleSource.name(from)) : '';
  ruleFrom.close();
  if (r) ruleTrial.run(); else ruleTrial.clear();
}
const readRule = () => ({ name: $('rName').value, source: $('rSource').value, pattern: $('rPattern').value, title: $('rTitle').value, message: $('rMessage').value, severity: $('rSeverity').value,
  targets: pickers.rule.get(), tags: parseTags($('rTags').value), folder: $('rFolder').value, enabled: $('rEnabled').checked });

function ruleBar() {
  if (!pickers.rule || !monitoringDesk) return; // still starting
  monitoringDesk.bar({ heading: 'ruleHeading', save: 'rSave', cancel: 'rCancel', remove: 'rDelete' });
  const title = $('rTitle').value.trim(), severity = $('rSeverity').value || 'error';
  $('rPreview').hidden = !title;
  $('rPreview').className = 'bar ' + severity;
  $('rPreview').textContent = barText(barLabel(severity), title, $('rMessage').value.trim());
}

// "Would have fitted x of the last y events": the pattern tried on the inbound log, the way the
// server decides (the first fitting rule wins). Nothing is saved or sent.
const ruleTrial = (() => {
  let timer, last = null, asked = 0;
  function draw() {
    const box = $('rTrial');
    if (!last) return box.replaceChildren();
    const r = last;
    let text;
    if (!r.checked) text = r.days ? t('rule_trial_none', 'The inbound log holds no events yet to compare with.')
      : t('rule_trial_off', 'The inbound log is switched off: there are no earlier events to compare with.');
    else {
      text = fill(t('rule_trial', 'Would have fitted {matched} of the last {checked} events.', r.checked), r);
      // Chinese and Japanese put no space between sentences.
      if (r.earlier) text += (/^(ja|zh)/.test(meta.language || '') ? '' : ' ') + fill(t('rule_trial_earlier', 'A rule further up takes {earlier} of them first (the first fitting rule wins).', r.earlier), r);
    }
    box.replaceChildren(text);
  }
  async function run() {
    clearTimeout(timer);
    const pattern = $('rPattern').value.trim(), n = ++asked;
    if (!pattern) { last = null; return draw(); }
    try {
      const r = await api('POST', '/api/admin/rules/trial', { pattern, id: monitoringDesk.id() || '', source: $('rSource').value });
      if (n === asked) { last = r; draw(); }
    } catch { if (n === asked) { last = null; draw(); } }
  }
  return { run, redraw: draw, clear: () => { clearTimeout(timer); asked++; last = null; draw(); },
    later: () => { clearTimeout(timer); timer = setTimeout(run, 300); } };
})();

// "Make a rule from it": the rule form filled from an inbound log entry or a waiting message.
// Saved only when the admin clicks save.
const ruleFrom = (() => {
  let ev = null, kind = '', title = '';
  const titleFor = (k) => {
    if (k === 'exact' || k === 'title') return ev.title || ev.key || (ev.host + '/' + ev.service);
    return ev.title ? '{title}' : '{host}: {service}';
  };
  function pick(k, first) {
    kind = k;
    const c = ev.choices.find((x) => x.kind === k);
    $('rPattern').value = c.pattern;
    // The title follows the choice as long as it is still the proposed one.
    const next = titleFor(k);
    if (first || $('rTitle').value === title) $('rTitle').value = next;
    title = next;
    ruleBar(); ruleTrial.run();
  }
  function draw() {
    if (!ev) return;
    const what = [ev.host && ev.service ? ev.host + ' / ' + ev.service : ev.host || ev.service, ev.title].filter(Boolean).join(' – ') || ev.key;
    $('rFromWhat').textContent = fill(t(ev.integration_name ? 'rule_from_what' : 'rule_from_what_plain', 'From: {integration}, {what}'),
      { integration: ev.integration_name, what });
    $('rChoices').replaceChildren(h('legend', {}, t('rule_from_scope', 'The rule applies to')),
      ...ev.choices.map((c) => {
        const input = h('input', { type: 'radio', name: 'rScope', value: c.kind, onchange: () => pick(c.kind) });
        input.checked = c.kind === kind;
        return h('label', { class: 'check' }, input, h('span', {}, t('rule_from_' + c.kind, c.kind), h('code', {}, c.pattern)));
      }));
    $('rFrom').hidden = false;
  }
  async function open(q) {
    let d;
    try { d = await api('GET', '/api/admin/rules/suggest?' + new URLSearchParams(q)); } catch (e) { return refused(e); }
    // The proposal takes the place of a rule being written.
    if (!drafts.mayDrop('rule') || !go('rules/monitoring')) return;
    monitoringDesk.start(null);
    $('rFolder').value = '';
    ruleSource.options($('rSource'), d.source || '');
    ev = d;
    $('rSeverity').value = ['error', 'warning', 'info'].includes(d.severity) ? d.severity : '';
    $('rMessage').value = '{message}';
    pick(d.choices[0].kind, true);
    draw(); ruleBar();
    $('ruleForm').scrollIntoView({ behavior: 'smooth', block: 'start' });
    $('rFrom').querySelector('input:checked').focus({ preventScroll: true });
  }
  function close() { ev = null; kind = ''; title = ''; $('rFrom').hidden = true; $('rChoices').replaceChildren(); $('rFromWhat').textContent = ''; }
  return { open, close, redraw: draw };
})();

// "Which rule applies?" for monitoring: the event typed in or taken from the inbound log, run by
// the server through the same evaluation as a real alert. Nothing is stored or sent.
const ruleCheck = (() => {
  let last = null;
  const RESULTS = {
    rule: (r) => fill(t('check_result_rule', 'Rule {n} “{rule}” applies: the message would be published without approval.'), { n: r.rule.position, rule: r.rule.name || r.rule.pattern }),
    published: () => t('check_result_published', 'No rule applies: the message would be published as received.'),
    draft: () => t('check_result_draft', 'No rule applies: the message would be held for approval.'),
    dropped: () => t('check_result_dropped', 'No rule applies: the alert would be dropped, nobody sees it.'),
  };
  function draw() {
    const box = $('mcResult');
    if (!last) return box.replaceChildren();
    const r = last, i = r.incident;
    const line = (name, text) => h('div', { class: 'line' }, h('strong', {}, name + ': '), text);
    const result = (RESULTS[r.result] || (() => r.result))(r);
    box.replaceChildren(...[
      // With a message open, a real alert would only repeat it: that comes first, the rules after.
      r.open ? [
        h('p', { class: 'warn' }, h('strong', {}, t('check_open', 'A message for this alert is open right now: a real alert would only count as a repeat of it.'))),
        line(t('check_after_close', 'Once that message is resolved'), result),
      ] : h('strong', {}, result),
      i ? [
        line(t('recipients', 'Recipients'), i.targets.length ? i.targets.map(targetLabel).join(', ') : everyone()),
        h('div', { class: 'line' }, h('strong', {}, (i.status === 'draft' ? t('check_bar_after_approval', 'The bar after approval') : t('check_bar', 'The bar would read')) + ':')),
        h('div', { class: 'bar ' + i.severity }, barText(barLabel(i.severity), i.title, i.message)),
        i.delay_seconds > 0 && i.status !== 'draft' ? h('p', { class: 'hint' }, fill(t('check_delay', 'Shown after {seconds} s, unless it has recovered by then.'), { seconds: i.delay_seconds })) : null,
      ] : null,
      h('div', { class: 'line' }, h('strong', {}, t('check_path', 'How it would be decided'))),
      h('ol', {}, r.path.map((s) => h('li', {}, inbound.stepText(s)))),
    ].flat().filter(Boolean));
  }
  async function run(body) {
    say('mcMsg', '');
    try { last = await api('POST', '/api/admin/rules/check', body); draw(); return last; } catch (e) { last = null; draw(); say('mcMsg', e.message); }
  }
  const typed = () => run({ integration: $('mcIntegration').value, host: $('mcHost').value, service: $('mcService').value,
    title: $('mcTitle').value, message: $('mcMessage').value, severity: $('mcSeverity').value });
  async function fromLog(id) {
    if (!go('rules/monitoring')) return;
    $('ruleDesk').classList.add('open');
    const r = await run({ inbound: id });
    if (r) {
      $('mcMore').open = true;
      $('mcIntegration').value = r.integration.id;
      $('mcHost').value = r.event.host; $('mcService').value = r.event.service;
      $('mcTitle').value = r.event.title; $('mcMessage').value = r.event.message;
      $('mcSeverity').value = ['error', 'warning', 'info'].includes(r.event.severity) ? r.event.severity : 'error';
    }
    $('mcHeading').scrollIntoView({ behavior: 'smooth', block: 'start' });
  }
  function integrations(list) {
    const pick = $('mcIntegration'), was = pick.value;
    pick.replaceChildren(...(list.length ? list.map((g) => h('option', { value: g.id }, g.name))
      : [h('option', { value: '' }, t('check_no_integration', 'Connect a source first'))]));
    pick.value = list.some((g) => g.id === was) ? was : (list[0] ? list[0].id : '');
    $('mcCheck').disabled = !list.length;
  }
  $('mcCheck').addEventListener('click', typed);
  for (const id of ['mcHost', 'mcService', 'mcTitle']) $(id).addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); typed(); } });
  return { fromLog, integrations, redraw: draw };
})();

// ---- rules of the silent alarm --------------------------------------------------------------

const ALARM_FALLBACKS = { all: ['alarm_fallback_all', 'Every computer'], targets: ['alarm_fallback_targets', 'Fallback recipients'],
  off: ['alarm_fallback_off', 'Only flag it'] };
const alarmRuleTargets = (r) => [...r.sources, ...r.targets, ...r.fallback_targets,
  ...(r.escalation || []).flatMap((step) => step.targets)];
const labelList = (targets) => (targets.length ? targets.map(targetLabel).join(', ') : everyone());
const stepText = (e) => e.minutes + ' ' + t('alarm_step_unit', 'min') + ': ' + (e.all ? t('alarm_step_all', 'to every computer') : labelList(e.targets));
const stepsText = (steps) => (steps.length ? steps.map(stepText).join(' · ') : t('alarm_steps_none', 'no escalation'));
const fallbackText = (kind, targets) => (kind === 'targets' ? labelList(targets) : t(...ALARM_FALLBACKS[kind]));

// Rules of the silent alarm: who raises it decides who gets it.
const drawAlarmRule = (r, n, list) => ruleRow(alarmDesk, r, n, list, { look: 'alarm', name: r.name,
  detail: [h('span', {}, r.sources.map(targetLabel).join(', ') + ' → ' + labelList(r.targets))] });

// What applies when no rule fits: kept in the settings, shown and changed like a rule.
const ALARM_FIELDS = ['alarm_targets', 'alarm_fallback', 'alarm_fallback_targets', 'alarm_escalation', 'alarm_title', 'alarm_message'];
const alarmRest = () => ({ id: REST, ...Object.fromEntries(ALARM_FIELDS.map((k) => [k, settings[k]])) });

function fillAlarmRule(r) {
  const rest = !!r && r.id === REST;
  $('alarmRuleForm').hidden = rest; $('alarmStandardForm').hidden = !rest;
  $('arSave').setAttribute('form', rest ? 'alarmStandardForm' : 'alarmRuleForm');
  // The form left is as saved again: what was typed there was dropped, or saved.
  if (rest || drafts.changed('standard')) fillStandard();
  $('alarmRuleForm').reset();
  for (const p of [pickers.ruleSources, pickers.ruleTargets, pickers.ruleFallback]) p.clear();
  ruleSteps.set([]);
  if (r && !rest) {
    $('arName').value = r.name; $('arTags').value = (r.tags || []).join(' '); $('arFolder').value = r.folder || '';
    $('arEnabled').checked = r.enabled;
    pickers.ruleSources.set(r.sources); pickers.ruleTargets.set(r.targets);
    $('arEscalation').value = r.escalation ? 'own' : ''; ruleSteps.set(r.escalation || []);
    $('arFallback').value = r.fallback || ''; pickers.ruleFallback.set(r.fallback_targets || []);
    $('arTitle').value = r.title || ''; $('arMessage').value = r.message || '';
  }
  $('arTexts').open = !!r && !!(r.title || r.message);
  $('arWhich').replaceChildren(); say('arWhichMsg', '');
  drafts.mark('alarmRule');
}
const readAlarmRule = () => {
  const fallback = $('arFallback').value || null;
  return { enabled: $('arEnabled').checked, name: $('arName').value, tags: parseTags($('arTags').value), folder: $('arFolder').value,
    sources: pickers.ruleSources.get(), targets: pickers.ruleTargets.get(),
    escalation: $('arEscalation').value === 'own' ? ruleSteps.get() : null,
    fallback, fallback_targets: fallback === 'targets' ? pickers.ruleFallback.get() : [],
    title: $('arTitle').value.trim() || null, message: $('arMessage').value.trim() || null };
};

function alarmBar() {
  if (!alarmDesk || !ruleSteps) return; // still starting
  $('arFallbackBox').hidden = $('arFallback').value !== 'targets';
  $('sAlarmFallbackBox').hidden = $('sAlarmFallback').value !== 'targets';
  // Steps out of sight count for nothing: a wrong number there must not hold up saving either.
  const own = $('arEscalation').value === 'own';
  $('arStepsBox').hidden = !own;
  for (const el of $('arSteps').querySelectorAll('input[type=number]')) el.disabled = !own;
  alarmDesk.bar({ heading: 'arHeading', save: 'arSave', cancel: 'arCancel', remove: 'arDelete' });
  const rest = alarmDesk.id() === REST;
  $('alarmRest').classList.toggle('chosen', rest); $('alarmRest').setAttribute('aria-pressed', String(rest));
  drawCourse();
}

// "How this alarm runs", from what is entered. As alarm.rs decides it: the fallback counts while nobody among the
// recipients is online; the steps count from the moment it was raised, until somebody takes care of it; the all-clear
// is possible 2 minutes after that (CLEAR_AFTER_SECONDS), and without it the alarm goes to everyone after 5
// (CLAIM_TIMEOUT_SECONDS).
const CLEAR_AFTER = 2, CLAIM_TIMEOUT = 5;
function drawCourse() {
  const rest = alarmDesk.id() === REST;
  const saved = (list) => (list || []).map((x) => ({ minutes: x.minutes, targets: x.all ? [] : x.targets }));
  const first = (rest ? pickers.alarm : pickers.ruleTargets).chosen();
  const steps = rest ? alarmSteps.chosen() : $('arEscalation').value === 'own' ? ruleSteps.chosen() : saved(settings.alarm_escalation);
  const [kind, extra] = rest ? [$('sAlarmFallback').value, pickers.alarmFallback.chosen()]
    : $('arFallback').value ? [$('arFallback').value, pickers.ruleFallback.chosen()] : [settings.alarm_fallback, settings.alarm_fallback_targets];
  const who = (list) => (!list ? t('alarm_rule_no_source', 'Nobody chosen yet') : list.length ? labelList(list) : t('alarm_course_all', 'every computer'));
  const after = (n) => fill(t('alarm_course_after', 'After {n} min'), { n });
  const add = (list, key = 'alarm_course_add', text = 'Also to {who}') => (list ? fill(t(key, text), { who: who(list) }) : who(null));
  const end = settings.alarm_minutes || 0;
  let all = !!first && !first.length;
  const rows = [[t('alarm_course_now', 'At once'), first && !first.length ? everyone() : who(first)]];
  if (!all) rows.push([t('alarm_fallback_short', 'Nobody online'), kind === 'off' ? t('alarm_course_flag', 'Only a note under “Messages”') : add(kind === 'all' ? [] : extra)]);
  for (const x of steps.slice().sort((a, b) => a.minutes - b.minutes)) {
    rows.push([after(x.minutes), end && x.minutes >= end ? t('alarm_course_late', 'Never comes to this: the alarm ends before.')
      : all ? t('alarm_course_nothing', 'Changes nothing: the alarm goes to everyone already.')
      : add(x.targets, 'alarm_course_step', 'Also to {who}, if nobody has taken care of it yet')]);
    if (x.targets && !x.targets.length && !(end && x.minutes >= end)) all = true;
  }
  rows.push([t('alarm_course_claimed', 'Taken care of'), fill(t('alarm_course_claimed_text', 'All recipients see by whom; the all-clear is possible after {n} minutes.'), { n: CLEAR_AFTER })],
    [fill(t('alarm_course_plus', '+ {n} min'), { n: CLAIM_TIMEOUT }), t('alarm_course_expired', 'Without the all-clear the alarm goes to every computer.')]);
  if (end) rows.push([after(end), t('alarm_course_end', 'The alarm ends by itself.')]);
  $('arCourse').replaceChildren(...rows.map(([when, what]) => h('li', {}, h('strong', {}, when), h('span', {}, what))));
  const open = all || kind === 'all' || [first, kind === 'targets' ? extra : [], ...steps.map((x) => x.targets)].some((list) => list && list.includes('host:*'));
  $('arSecret').textContent = open ? t('alarm_course_open', 'Not confidential: this alarm can go to every computer even if nobody has taken care of it yet.')
    : fill(t('alarm_course_secret', 'Stays with the chosen recipients, except {n} minutes after somebody took care of it without the all-clear.'), { n: CLAIM_TIMEOUT });
}

const planRule = (p) => (p.rule ? fill(t('alarm_rule_name', 'Rule “{name}”'), { name: p.rule }) : t('alarm_rule_standard', 'No rule fits: “For everyone else” applies'));
// What an alarm would do, in lines of a name and a text.
const planLines = (p) => [
  [t('recipients', 'Recipients'), labelList(p.targets)],
  [t('alarm_escalation_short', 'Escalation'), stepsText(p.escalation)],
  [t('alarm_fallback_short', 'Nobody online'), fallbackText(p.fallback, p.fallback_targets)]];

// Read only: what an alarm from this computer and user would do with the saved settings.
async function whichAlarmRule() {
  const out = $('arWhich');
  try {
    const d = await api('GET', '/api/admin/alarm/rule?' + new URLSearchParams({ computer: $('arComputer').value.trim(), user: $('arUser').value.trim() }));
    out.replaceChildren(
      h('p', { class: 'hint', style: 'margin-top:0' }, [d.user, d.computer.toUpperCase()].filter(Boolean).join(' · ')),
      h('strong', {}, planRule(d.plan)),
      ...planLines(d.plan).map(([name, text]) => h('div', { class: 'line' }, h('strong', {}, name + ': '), text)),
      ...(d.account_unknown ? [h('p', { class: 'hint' }, t('alarm_which_account',
        'Entra ID groups could not be checked: this user has not proved an account at this computer yet.'))] : []));
    say('arWhichMsg', '');
  } catch (e) { out.replaceChildren(); say('arWhichMsg', e.message); }
}

// ---- notification groups ---------------------------------------------------------------

// The server carries a new name into the settings of the silent alarm and into both kinds of rules.
// Do the same in what is open here, also in forms not saved yet, without loading the page again.
async function teamRenamed(from, to) {
  for (const p of [...Object.values(pickers), alarmSteps, ruleSteps]) p.rename('team:' + from, 'team:' + to);
  drafts.rename('team:' + from, 'team:' + to); compose.rename('team:' + from, 'team:' + to);
  try {
    const now = await api('GET', '/api/admin/settings');
    for (const key of ALARM_FIELDS) settings[key] = now[key];
  } catch (e) { return alertError(e); }
  alarmRules.load(); monitoringRules.load();
}

async function refreshDirectory() {
  try { directory = await api('GET', '/api/admin/targets'); } catch { return; }
  for (const p of Object.values(pickers)) p.refresh();
  alarmSteps.refresh(); ruleSteps.refresh();
}

// The groups: a list, and beside it the group chosen. Has what the editor of the rules asks of a rule list.
const teams = (() => {
  let list = [], places = null, asked = 0;
  const lc = (x) => x.toLowerCase();
  // A group or OU of the directory stands in the list like one of one's own, but only to look at.
  const foreign = (target) => ({ id: target, foreign: true, name: shortLabel(target)[0], targets: [target] });
  const find = (id) => list.find((x) => x.id === id) || (id && stars.can(id) ? foreign(id) : undefined);
  const targetOf = (team) => (team.foreign ? team.id : 'team:' + team.name);
  // Those with a star; the search finds all others.
  function fromDirectory(text) {
    const known = [...(directory.groups || []).map((x) => 'group:' + x), ...(directory.ous || []).map((x) => 'ou:' + x),
      ...Object.keys((directory.entra || {}).names || {}).filter((x) => x.startsWith('entra-group:'))];
    const starred = stars.all().map((x) => x.target).filter((x) => !x.startsWith('team:'));
    return [...new Map([...starred, ...(text ? known : [])].map((x) => [lc(x), x])).values()].map(foreign)
      .filter((x) => !text || lc(x.name).includes(text)).slice(0, 50);
  }
  // Where groups are named: both kinds of rules, sources, settings, and messages that are not over.
  async function lookUp() {
    const n = ++asked;
    const get = (path) => api('GET', '/api/admin/' + path);
    let s, monitoring, alarm, srcs, open, texts;
    try { [s, monitoring, alarm, srcs, open, texts] = await Promise.all([get('settings'), get('rules'), get('alarm/rules'), get('integrations'), get('incidents'), get('templates')]); } catch (e) { return alertError(e); }
    if (n !== asked) return;
    const found = new Map();
    const note = (targets, kind, name, visit) => {
      for (const x of new Set(targets.filter(stars.can).map(lc))) (found.get(x) || found.set(x, []).get(x)).push({ kind, name, visit });
    };
    const steps = (x) => x.flatMap((step) => step.targets || []);
    note([...s.alarm_targets, ...s.alarm_fallback_targets, ...steps(s.alarm_escalation)], t('alarm', 'Silent alarm'), t('alarm_rest', 'For everyone else'),
      () => { if (go('rules/alarm')) alarmDesk.choose(alarmRest()); });
    for (const r of alarm.rules) note(alarmRuleTargets(r), t('alarm', 'Silent alarm'), r.name, async () => { if (!go('rules/alarm')) return; await alarmRules.load(); alarmRules.jump(r.id); });
    for (const r of monitoring.rules) note(r.targets, t('team_place_rule', 'Rule, monitoring'), r.name || r.title || r.pattern, async () => { if (!go('rules/monitoring')) return; await monitoringRules.load(); monitoringRules.jump(r.id); });
    for (const g of srcs.integrations) note(g.targets, t('team_place_source', 'Source, alerts without a rule'), g.name, () => { if (go('monitoring')) sources.visit(g.id); });
    note(s.offline_admin_recipients || [], t('team_place_offline', 'Server not reachable'), t('offline_admins', 'Admin recipients'), () => { if (go('settings/offline')) { offline.choose('server_only'); $('sOfflineAdmins').scrollIntoView({ block: 'center' }); } });
    for (const x of texts.templates) note(x.targets, t('template', 'Template'), x.name, () => compose.template(x));
    for (const i of open.incidents.filter((x) => x.status === 'active' || x.status === 'draft')) {
      const plan = (i.alarm && i.alarm.plan) || {};
      note([...i.targets, ...(plan.targets || []), ...(plan.fallback_targets || []), ...steps(plan.escalation || [])], t('team_place_message', 'Open message'), i.title, () => go('incidents'));
    }
    places = found;
    draw(); drawPlaces();
  }
  const placesOf = (team) => places.get(lc(targetOf(team))) || [];
  const usedText = (team) => { const n = placesOf(team).length; return n ? fill(t('used_times', 'used {n} times', n), { n }) : t('not_used', 'Not used'); };
  // Numbers: beside every group in the list, and for what is entered in the form.
  const entered = () => { const team = find(teamDesk.id()); return team && team.foreign ? team.targets : pickers.team.peek(); };
  const count = reach.watch(() => [...shownRows().map((x) => [targetOf(x)]), ...(entered().length ? [entered()] : [])], () => { draw(); drawReach(); });
  function drawReach() {
    const now = entered(), n = now.length ? reach.count(now) : null, unknown = now.length ? reach.unknown(now) : [];
    $('tReach').replaceChildren(...(!now.length ? [h('p', { class: 'hint' }, t('team_reach_new', 'The number appears here once somebody belongs to it.'))]
      : unknown.length ? [h('p', {}, fill(t('reach_unknown_who', 'How many this reaches is unknown: {names}'), { names: unknown.map((x) => shortLabel(x)[0]).join(', ') }))]
      : n === null ? [h('p', { class: 'hint' }, '…')] : [h('p', { class: 'big' }, h('strong', {}, String(n)), ' ' + t('desks_word', 'desks', n)), h('p', { class: 'hint' }, t('team_reach_hint', 'On a terminal server every user signed in counts. Nobody counts twice.'))]));
    drawTile();
  }
  // The place of its tile, for a group with a star.
  function drawTile() {
    const team = find(teamDesk.id()), at = team ? stars.at(targetOf(team)) : -1, all = stars.all().length;
    $('tTile').hidden = at < 0 || all < 2;
    $('tFront').setAttribute('aria-disabled', String(at <= 0)); $('tBack').setAttribute('aria-disabled', String(at >= all - 1));
    $('tTileAt').textContent = fill(t('tile_at', 'Tile {n} of {all}'), { n: at + 1, all });
  }
  function move(by, button) { if (button.getAttribute('aria-disabled') !== 'true') stars.move(targetOf(find(teamDesk.id())), by); }
  function drawPlaces() {
    const team = find(teamDesk.id()), box = $('tPlaces');
    if (!team || !places) return box.replaceChildren(h('p', { class: 'hint' }, team ? '…' : t('team_places_new', 'It is listed here once the group is used.')));
    const at = placesOf(team), SHOWN = 50;
    box.replaceChildren(...(at.length ? at.slice(0, SHOWN).map((p) => h('button', { type: 'button', class: 'place', onclick: p.visit }, h('strong', {}, p.name), h('small', {}, p.kind)))
      : [h('p', { class: 'hint' }, t('team_places_none', 'Nowhere yet: choose it as a recipient in a rule or a message.'))]),
      ...(at.length > SHOWN ? [h('p', { class: 'hint' }, fill(t('team_places_more', 'and {count} more'), { count: at.length - SHOWN }))] : []));
  }
  const wanted = () => lc($('tFilter').value.trim());
  const ownRows = () => { const text = wanted(); return list.filter((x) => !text || lc([x.name, ...x.targets.map(targetLabel)].join(' ')).includes(text)); };
  const shownRows = () => [...ownRows(), ...fromDirectory(wanted())];
  function row(x) {
    const target = targetOf(x), on = x.id === teamDesk.id(), gone = x.foreign && stars.all().some((s) => s.target === target && !s.found);
    const members = x.foreign ? shortLabel(target)[1] : x.targets.slice(0, 3).map(targetLabel).join(', ') + (x.targets.length > 3 ? ' +' + (x.targets.length - 3) : '');
    return h('div', { class: 'teamrow' + (on ? ' chosen' : '') },
      h('button', { type: 'button', class: 'team', 'data-team': x.id, 'aria-pressed': String(on), onclick: () => teamDesk.choose(x) },
        h('strong', {}, x.name), h('small', {}, members),
        h('small', {}, [gone ? t('favourite_gone', 'not found') : reach.text([target]), places ? usedText(x) : '', meta.uplink && x.shared ? t('team_shared', 'shared') : ''].filter(Boolean).join(' · '))),
      stars.button(target));
  }
  function draw() {
    const box = $('teams'), own = ownRows(), others = fromDirectory(wanted()), at = document.activeElement;
    const focus = box.contains(at) && (at.dataset.team ? ['team', at.dataset.team] : ['star', at.dataset.star]);
    const head = (text) => h('h3', { class: 'teamsec' }, text);
    box.replaceChildren(...(own.length || others.length ? [...(others.length && own.length ? [head(t('teams_own', 'Your groups'))] : []), ...own.map(row), ...(others.length ? [head(t('teams_directory', 'From the directory'))] : []), ...others.map(row)]
      : [h('div', { class: 'empty' }, list.length ? t('no_match', 'No match.') : t('no_teams', 'Your groups are listed here. “New group” creates the first one.'))]));
    if (focus) [...box.querySelectorAll('button')].find((el) => el.dataset[focus[0]] === focus[1])?.focus({ preventScroll: true });
  }
  const focusOn = (id) => [...$('teams').querySelectorAll('.team')].find((el) => el.dataset.team === id)?.focus({ preventScroll: true });
  async function load() {
    let d;
    try { d = await api('GET', '/api/admin/teams'); } catch (e) { return alertError(e); }
    list = d.teams;
    draw(); teamDesk.follow(); drawPlaces(); drawReach(); count(true);
    const shared = list.filter((team) => team.shared).map((team) => team.name);
    $('sHubGroups').textContent = shared.length
      ? fill(t('hub_sees_groups', 'Your service provider sees these groups: {groups}'), { groups: shared.join(', ') })
      : t('hub_sees_no_groups', 'Your service provider sees none of your notification groups.');
  }
  async function store({ id, ...body }) {
    const was = find(id);
    let saved;
    try { saved = id ? await api('PUT', '/api/admin/teams/' + id, body) : await api('POST', '/api/admin/teams', body); } catch (e) {
      if (e.status === 409) e.message = t('team_exists', 'A notification group with this name exists.');
      throw e;
    }
    if (was) await teamRenamed(was.name, saved.name || body.name.trim());
    drafts.mark('team'); // saved: the list may follow
    await load(); refreshDirectory(); lookUp();
    return { id: id || saved.id };
  }
  async function remove(team) {
    if (!confirm(fill(t('team_delete_confirm', 'Delete the notification group “{name}”?'), { name: team.name }))) return false;
    try { await api('DELETE', '/api/admin/teams/' + team.id); } catch (e) { if (e.status !== 404) { alertError(e); say('teamMsg', e.message); return false; } }
    teamDesk.reset(); await load(); refreshDirectory(); lookUp();
    say('teamMsg', fill(t('team_deleted', 'Group “{name}” deleted.'), { name: team.name }), true);
    return true;
  }
  // From elsewhere: a recipient that is a group, one's own or of the directory.
  async function open(target) {
    if (!go('deploy/groups')) return;
    await load();
    const team = target.startsWith('team:') ? list.find((x) => lc(targetOf(x)) === lc(target)) : find(target);
    if (team) { $('tFilter').value = ''; draw(); teamDesk.choose(team); }
  }
  $('tFilter').addEventListener('input', () => { draw(); count(); });
  $('tFront').addEventListener('click', (ev) => move(-1, ev.currentTarget));
  $('tBack').addEventListener('click', (ev) => move(1, ev.currentTarget));
  return { load, open, lookUp, store, remove, find, count, all: () => list, redraw: () => { draw(); drawPlaces(); drawReach(); count(); }, entered: () => { drawReach(); count(); }, reveal: () => { $('tFilter').value = ''; }, focus: focusOn };
})();
function fillTeam(team) {
  $('teamForm').reset(); pickers.team.clear();
  const foreign = !!(team && team.foreign);
  $('teamForm').classList.toggle('foreign', foreign);
  if (foreign) {
    $('tForeign').textContent = shortLabel(team.id)[1] + '. ' + t('directory_members', 'Its members are kept in the directory, not here.');
    $('tForeignWho').textContent = team.id.startsWith('ou:') ? t('directory_all_users', 'All users in it and below.') : t('directory_all_members', 'All members, also those of nested groups.');
  } else if (team) { $('tName').value = team.name; pickers.team.set(team.targets); $('tShared').checked = team.shared; }
}
const readTeam = () => ({ name: $('tName').value, targets: pickers.team.get(), ...(meta.uplink ? { shared: $('tShared').checked } : {}) });
function teamBar() {
  if (!teamDesk) return;
  teamDesk.bar({ heading: 'teamHeading', save: 'teamSave', cancel: 'teamCancel', remove: 'teamDelete' });
  const team = teams.find(teamDesk.id());
  if (team && team.foreign) $('teamHeading').textContent = team.name;
  teams.entered();
}

// The forms are filled from the server, except those with changes not saved yet. force: fill them all the same.
async function loadSettings(force) {
  try { settings = await api('GET', '/api/admin/settings'); } catch (e) { return alertError(e); }
  setPages.fillAll(force);
  if (force || !drafts.changed('standard')) fillStandard();
  $('alarmRulesOff').hidden = !!settings.alarm_enabled;
  alarmRules.load();
  drawNotifyState();
  loadTestMode();
  $('sTestComputerList').replaceChildren(...(directory.computers || []).slice(0, 2000).map((c) => h('option', { value: c })));
  $('logoBox').hidden = !meta.has_logo;
  loadLanguages();
  teams.load();
  $('sHubBox').hidden = !meta.uplink;
  $('tSharedBox').hidden = !meta.uplink;
  if (meta.uplink) {
    try {
      const u = await api('GET', '/api/admin/uplink');
      $('sHubStatus').textContent = u.last_error
        ? t('hub_error', 'Not connected to the service provider:') + ' ' + u.last_error
        : u.last_ok ? t('hub_ok', 'Connected to your service provider, last contact') + ' ' + when(u.last_ok)
        : t('hub_connecting', 'Connecting to your service provider…');
    } catch { /* status is informational */ }
  }
  loadEntra();
  loadLicense();
  drawPreview();
}

// The standard settings of the silent alarm: they stand with its rules.
function fillStandard() {
  $('sAlarmFallback').value = settings.alarm_fallback;
  pickers.alarm.set(settings.alarm_targets || []);
  pickers.alarmFallback.set(settings.alarm_fallback_targets || []);
  alarmSteps.set(settings.alarm_escalation || []);
  $('sAlarmTitle').value = settings.alarm_title; $('sAlarmMessage').value = settings.alarm_message;
  $('sAlarmTexts').open = !!(settings.alarm_title || settings.alarm_message);
  drafts.mark('standard');
  alarmBar();
}

async function saveStandard() {
  settings = await api('PUT', '/api/admin/settings', { alarm_targets: pickers.alarm.get(), alarm_fallback: $('sAlarmFallback').value,
    alarm_fallback_targets: pickers.alarmFallback.get(), alarm_escalation: alarmSteps.get(),
    alarm_title: $('sAlarmTitle').value, alarm_message: $('sAlarmMessage').value });
  return { id: REST };
}

// ---- Entra ID: sync state, recipients in use, connection test ------------------------------

async function loadEntra() {
  let d;
  try { d = await api('GET', '/api/admin/entra'); } catch { return; /* status is informational */ }
  $('sEntraBox').hidden = !d.enabled;
  if (!d.enabled) return;
  const count = d.targets.length;
  $('sEntraStatus').textContent = d.last_sync
    ? fill(d.stale ? t('entra_stale', 'Out of date: last complete sync {when}. Messages use the members known then.')
      : t('entra_ok', 'Synced {when}, {count} recipients in use.', count), { when: when(d.last_sync), count })
    : t('entra_waiting', 'Not synced yet.');
  $('sEntraStatus').style.color = d.last_error || d.stale ? 'var(--red)' : '';
  $('sEntraTable').hidden = !count;
  // Loaded again while somebody is in the list: the focus stays at its recipient.
  const list = $('sEntraTargets'), at = list.contains(document.activeElement) && document.activeElement.closest('tr').dataset.target;
  list.replaceChildren(...d.targets.map((x) => h('tr', { 'data-target': x.target },
    h('td', { title: x.target, style: 'white-space:normal' }, targetLabel(x.target),
      x.error ? h('div', { class: 'msg bad', style: 'margin:0' }, x.error) : null),
    h('td', {}, fill(t('entra_n_members', '{n} members', x.members), { n: x.members })),
    h('td', {}, h('button', { type: 'button', class: 'btn small ghost', onclick: () => showEntraMembers(x.target) }, t('entra_members', 'Members'))))));
  if (at) [...list.children].find((row) => row.dataset.target === at)?.querySelector('button').focus({ preventScroll: true });
}

async function showEntraMembers(target) {
  const box = $('sEntraMembers');
  try {
    const d = await api('GET', '/api/admin/entra/members?target=' + encodeURIComponent(target));
    box.replaceChildren(h('strong', {}, targetLabel(target)),
      d.members.length ? h('div', { class: 'table' }, h('table', {}, h('tbody', {}, d.members.map((m) => h('tr', {},
        h('td', { title: m.id }, m.name || m.id), h('td', {}, m.upn),
        h('td', {}, m.computers.length ? m.computers.join(', ') : t('entra_no_desktop', 'no computer verified')))))))
        : h('p', { class: 'hint' }, t('entra_members_none', 'This group has no users.')),
      d.more ? h('p', { class: 'hint' }, fill(t('entra_members_more', 'Only the first {n} are listed.'), { n: d.members.length })) : '');
  } catch (e) { box.replaceChildren(h('div', { class: 'msg bad' }, e.message)); }
}

async function testEntra() {
  const button = $('sEntraTest');
  button.disabled = true; say('sEntraMsg', '');
  try {
    const d = await api('POST', '/api/admin/entra/test');
    const failed = (d.checks || []).filter((c) => !c.ok).map((c) => c.permission + ': ' + c.error);
    if (d.ok) say('sEntraMsg', t('entra_test_ok', 'Sign-in and permissions are fine.'), true);
    else say('sEntraMsg', d.sign_in || failed.join(' · '));
  } catch (e) { say('sEntraMsg', e.message); }
  button.disabled = false;
  // Switched off, the button lost the focus.
  if (document.activeElement === document.body) button.focus();
  loadEntra();
}

// ---- sounds ------------------------------------------------------------------------

let soundInfo = {};
const SOUND_NAMES = { SystemAsterisk: 'Asterisk', SystemExclamation: 'Exclamation', SystemHand: 'Critical Stop',
  SystemNotification: 'System Notification', SystemDefault: 'Default Beep', 'Notification.Default': 'Notification',
  'Notification.IM': 'Instant Message', 'Notification.Mail': 'New Mail', 'Notification.Reminder': 'Reminder',
  'Notification.SMS': 'New Text Message' };

let soundsDrawn = '';
async function loadSounds() {
  try { soundInfo = await api('GET', '/api/admin/sounds'); } catch { return; }
  const kindName = (k) => settings['label_' + k] || t('sev_' + k, k);
  // Drawn again only when something is different: a list opened or a field in use stays as it is.
  const state = JSON.stringify([soundInfo, meta.language, soundInfo.kinds.map(kindName)]);
  if (state !== soundsDrawn) {
    const at = document.activeElement, focus = $('sSounds').contains(at) && at.id;
    $('sSounds').replaceChildren(...soundInfo.kinds.map((kind) => {
      const before = $('sound-' + kind);
      const choice = h('select', { id: 'sound-' + kind },
        h('option', { value: '' }, t('sound_none', 'No sound')),
        ...soundInfo.aliases.map((a) => h('option', { value: a }, 'Windows: ' + (SOUND_NAMES[a] || a))),
        h('option', { value: 'custom' }, t('sound_custom', 'Own sound (WAV)')));
      choice.value = before ? before.value : settings['sound_' + kind] || '';
      const file = $('soundFile-' + kind) || h('input', { type: 'file', id: 'soundFile-' + kind, accept: 'audio/wav,.wav' }); // a file chosen stays chosen
      file.setAttribute('aria-label', kindName(kind) + ': ' + t('sound_custom', 'Own sound (WAV)'));
      const has = soundInfo.uploaded[kind];
      const listen = h('button', { type: 'button', class: 'btn small ghost', onclick: () => new Audio('/api/sounds/' + kind + '?' + has).play() },
        t('sound_play', 'Listen'));
      const drop = h('button', { type: 'button', class: 'btn small ghost', onclick: async () => {
        try { await api('DELETE', '/api/admin/sounds/' + kind); say('soundsMsg', ''); } catch (e) { say('soundsMsg', e.message); }
        await loadSounds(); choice.isConnected || $('sound-' + kind).focus();
      } }, t('sound_remove', 'Remove file'));
      const own = h('div', { class: 'own' }, file, has ? h('div', { class: 'nowrow' }, listen, drop, h('span', { class: 'now' }, t('set_now', 'Takes effect right away'))) : null,
        has ? null : h('p', { class: 'hint' }, t('sound_missing', 'No file uploaded yet – this kind stays silent until you add one.')));
      const toggle = () => { own.hidden = choice.value !== 'custom'; };
      choice.addEventListener('change', toggle); toggle();
      return h('div', { class: 'set sound' }, h('div', { class: 'about' }, h('label', { for: 'sound-' + kind }, h('span', { class: 'dot ' + kind }), kindName(kind))),
        h('div', { class: 'ctl' }, choice, own));
    }));
    soundsDrawn = state;
    if (focus && $(focus)) $(focus).focus({ preventScroll: true });
  }
  setPages.markSounds();
  setPages.bar();
}

// ---- license: only ever a notice, nothing is blocked ----------------------------------

const fill = (text, values) => text.replace(/\{(\w+)\}/g, (m, k) => (k in values ? values[k] : m));

async function loadLicense() {
  let l;
  try { l = await api('GET', '/api/admin/license'); } catch { return; }
  const day = (ts) => new Date(ts * 1000).toLocaleDateString(meta.language || undefined);
  // Several installations with one key: the portal's sum counts for the limit.
  const shared = l.computers_total && l.computers_total > l.computers;
  const v = { n: l.computers, total: l.computers_total, free: l.free_limit, max: l.max_computers, licensee: l.licensee || '',
    until: l.good_until ? day(l.good_until) : '', since: l.last_ok ? day(l.last_ok) : '',
    state: t('license_state_' + l.state, l.state) };
  const notes = {
    unlicensed: l.kind === 'hub'
      ? t('license_note_hub', 'A hub needs a hub license. Enter it as LICENSE_KEY.')
      : t('license_note_unlicensed', '{n} computers use Notiflag. Up to {free} it is free; for more, please enter a license as LICENSE_KEY.', v.n),
    over_limit: fill(t('license_note_over', 'The license covers {max} computers, {n} are connected.'), shared ? { ...v, n: l.computers_total } : v),
    invalid: t('license_note_invalid', 'The license key does not work: {state}.'),
    stale: t('license_note_stale', 'The license portal has not been reachable since {since}, so the license could not be confirmed.'),
    unverified: t('license_note_unverified', 'The license portal cannot be reached, the license has not been confirmed yet.'),
    offline: t('license_note_offline', 'The license portal cannot be reached right now. The license stays valid until {until}.'),
  };
  const note = $('licenseNote');
  note.hidden = !l.notice;
  if (l.notice) note.textContent = fill(notes[l.notice] + ' ' + t('license_never_blocks', 'Messages keep working without restriction.'), v);
  let status;
  if (l.state === 'hub_connected') status = t('license_hub', 'Covered by your service provider.');
  else if (l.state === 'unlicensed' && l.kind === 'hub') status = t('license_note_hub', 'A hub needs a hub license. Enter it as LICENSE_KEY.');
  else if (l.state === 'unlicensed') status = fill(t('license_none', 'No license – free up to {free} computers ({n} connected).'), v);
  else if (l.state === 'valid') {
    const parts = [fill(t('license_valid', 'Licensed to {licensee}'), v)];
    parts.push(l.max_computers ? fill(t('license_max', '{n} of {max} computers'), v) : fill(t('license_unlimited', '{n} computers, no limit', v.n), v));
    if (shared) parts.push(fill(t('license_total', '{total} on all installations with this license'), v));
    if (l.valid_until) parts.push(t('license_until', 'valid until') + ' ' + day(l.valid_until));
    if (l.free) parts.push(t('license_free', 'free of charge'));
    if (l.last_ok) parts.push(t('license_checked', 'checked') + ' ' + when(l.last_ok));
    status = parts.join(' · ');
  } else status = fill(t('license_problem', 'License: {state}'), v);
  if (l.last_error) status += ' – ' + l.last_error;
  $('sLicense').textContent = status;
}

// ---- languages ---------------------------------------------------------------------

async function loadLanguages() {
  let list;
  try { list = await api('GET', '/api/admin/locales'); } catch { return; }
  $('langList').replaceChildren(...list.map((l) => {
    const origin = l.builtin ? (l.custom ? t('language_changed', 'built in, with own changes') : t('language_builtin', 'built in'))
      : t('language_custom', 'own file');
    const state = l.english_left ? fill(t('language_english_left', '{n} of {total} texts still in English'), { n: l.english_left, total: l.texts })
      : t('language_complete', 'complete');
    const notes = [origin, state];
    if (!l.reviewed) notes.push(t('language_unreviewed', 'machine translation – corrections welcome'));
    const download = h('a', { class: 'btn ghost small', href: '/api/locales/' + l.code, download: l.code + '.json', style: 'margin:0' },
      t('language_download', 'Download'));
    const remove = l.custom && h('button', { type: 'button', class: 'btn ghost small', style: 'margin:0 0 0 6px', onclick: async () => {
      if (!confirm(fill(t('language_remove_confirm', 'Remove the own file of {code}?'), { code: l.code }))) return;
      try { await api('DELETE', '/api/admin/locales/' + l.code); await boot(true); } catch (e) { say('langMsg', e.message); }
    } }, t('language_remove', 'Remove own file'));
    return h('tr', {}, h('td', {}, h('strong', {}, l.name), ' ', h('small', {}, l.code)),
      h('td', { style: 'white-space:normal' }, notes.join(' · ')), h('td', { style: 'text-align:right' }, download, remove));
  }));
}

async function uploadLanguage() {
  const file = $('langFile').files[0];
  if (!file) return say('langMsg', t('language_add', 'Upload language file') + '?');
  const text = await file.text();
  // Code: typed in, else from the file (_meta.code), else from the file name.
  let code = $('langCode').value.trim().toLowerCase();
  if (!code) { try { code = (JSON.parse(text)._meta || {}).code || ''; } catch { /* the server explains */ } }
  if (!code) code = file.name.replace(/\.json$/i, '').toLowerCase();
  try {
    const r = await api('PUT', '/api/admin/locales/' + encodeURIComponent(code), new Blob([text], { type: 'application/json' }));
    $('langFile').value = ''; $('langCode').value = '';
    await boot(true);
    const done = fill(t('language_uploaded', 'Language {code} loaded.'), { code: r.code });
    say('langMsg', r.placeholders.length
      ? done + ' ' + fill(t('language_placeholders', 'Check these texts – their placeholders such as {user} differ from English: {keys}'), { keys: r.placeholders.join(', ') })
      : done, !r.placeholders.length);
  } catch (e) { say('langMsg', e.message); }
}

// ---- shell -----------------------------------------------------------------------

// The menu stands on the customer's colour: white or dark text, whichever reads better on it. Marks
// (chosen entry, hover) go the other way, so the text on them reads even better.
function brandInk(color) {
  const part = (i) => { const v = parseInt(color.slice(i, i + 2), 16) / 255; return v <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4; };
  const light = 0.2126 * part(1) + 0.7152 * part(3) + 0.0722 * part(5);
  const dark = (light + .05) / .05 > 1.05 / (light + .05); // contrast to black against contrast to white
  $('side').classList.toggle('light', dark);
  $('side').style.setProperty('--on-brand', dark ? '#000' : '#fff');
  $('side').style.setProperty('--brand-mark', dark ? 'rgb(255 255 255/.4)' : 'rgb(0 0 0/.24)');
}

function applyBrand() {
  document.title = meta.name;
  $('brandName').textContent = meta.name;
  $('brandSub').textContent = meta.subtitle;
  // An add-on (the hub) shows its own product and version; the core version is in the tooltip.
  $('version').textContent = meta.product ? meta.product + ' v' + meta.product_version : 'Notiflag v' + meta.version;
  $('version').title = meta.product ? 'Notiflag Core ' + meta.version : '';
  drawUpdate();
  document.documentElement.style.setProperty('--brand', meta.color);
  brandInk(meta.color);
  document.documentElement.lang = meta.language;
  $('logo').hidden = !meta.has_logo;
  if (meta.has_logo) $('logo').src = '/api/logo?' + Date.now();
  // data-i18n-hub: the text for a server with a service provider; without one nothing mentions them.
  document.querySelectorAll('[data-i18n]').forEach((el) => {
    el.textContent = t((meta.uplink && el.dataset.i18nHub) || el.dataset.i18n, el.textContent);
  });
  document.querySelectorAll('[data-i18n-placeholder]').forEach((el) => { el.placeholder = t(el.dataset.i18nPlaceholder, el.placeholder); });
  document.querySelectorAll('[data-i18n-aria]').forEach((el) => { el.setAttribute('aria-label', t(el.dataset.i18nAria, el.getAttribute('aria-label'))); });
  document.querySelectorAll('[data-guide]').forEach((el) => {
    const [de, en] = el.dataset.guide.split('|');
    el.href = 'https://notiflag.de/' + (meta.language === 'de' ? 'doku/' + de : 'en/docs/' + en);
  });
  const standalone = meta.mode !== 'directory';
  $('userField').hidden = standalone;
  $('passLabel').textContent = standalone ? t('admin_token', 'Administrator token') : t('password', 'Password');
  $('loginHint').textContent = standalone ? t('login_hint_standalone', 'Use the ADMIN_TOKEN from the server configuration.')
    : t('login_hint_directory', 'Use your directory account. Only members of the administrator group may sign in.');
}

function showLogin() {
  clearInterval(timer);
  for (const id of TABS) $('tab-' + id).hidden = true;
  $('side').hidden = true;
  $('testBanner').hidden = true;
  $('login').hidden = false;
}

// The address follows the tab: a click adds a step to the browser's history; Back, Forward and
// an address changed by hand switch the tab (route). fromUrl: the address is already right.
function setHash(hash, fromUrl) {
  if (location.hash === hash) return;
  if (fromUrl) history.replaceState(null, '', hash); else history.pushState(null, '', hash);
}

function route() {
  if ($('side').hidden) return; // not signed in
  go(location.hash.slice(1), true);
}
window.addEventListener('hashchange', route);

// Opens a page: 'rules/alarm', or 'rules' for the sub-page last seen there. fromUrl: see setHash.
// Returns false when somebody chose to stay because of changes not saved yet.
function go(address, fromUrl) {
  let [tab, sub] = (MOVED[address] || address).split('/');
  if (!TABS.includes(tab)) tab = 'incidents';
  const subs = PAGES[tab] || []; // none: a page of an add-on
  // Messages always opens with what is going on, not with the form seen last.
  sub = subs.includes(sub) ? sub : (tab !== 'incidents' && lastSub[tab]) || subs[0] || '';
  if (!mayLeave(tab, sub)) {
    // Back or an address typed in: the address on screen is the one of the page again.
    if (fromUrl && location.hash !== here.address()) history.pushState(null, '', here.address());
    return false;
  }
  here.tab = tab; here.sub = sub;
  if (sub) lastSub[tab] = sub;
  for (const b of $('nav').children) {
    b.classList.toggle('on', b.dataset.tab === tab);
    if (b.dataset.tab === tab) b.setAttribute('aria-current', 'page'); else b.removeAttribute('aria-current');
  }
  for (const id of TABS) $('tab-' + id).hidden = id !== tab;
  if (subs.length) for (const el of $('tab-' + tab).querySelectorAll('[data-sub]')) {
    if (el.getAttribute('role') !== 'tab') { el.hidden = !el.dataset.sub.split(' ').includes(sub); continue; }
    el.classList.toggle('on', el.dataset.sub === sub);
    el.setAttribute('aria-selected', String(el.dataset.sub === sub));
  }
  setHash(here.address(), fromUrl);
  if (!fromUrl) window.scrollTo(0, 0); // a new page starts at its top; Back and Forward keep the place
  say('teamMsg', ''); say('homeMsg', '');
  if (sub === 'new') { compose.shown(); $('iTitle').focus({ preventScroll: true }); } else if (tab === 'incidents') compose.bar();
  if (tab === 'settings') setPages.shown();
  loadPage();
  return true;
}

// Changes on a page of the settings stay while another one of them is looked at. The standard settings of the silent alarm have their own page.
function mayLeave(tab, sub) {
  const left = [];
  if (tab !== 'settings') left.push('settings');
  if (tab !== 'rules' || sub !== 'alarm') left.push('standard');
  if (!drafts.mayDrop(...left)) return false;
  if (left.includes('settings') && drafts.changed('settings')) setPages.fillAll(true);
  if (left.includes('standard') && drafts.changed('standard')) fillStandard();
  return true;
}

// Fetches what the page on screen shows, and keeps the lists that change on their own up to date.
function loadPage() {
  clearInterval(timer);
  const { tab, sub } = here;
  const every = (load, seconds) => { load(); timer = setInterval(load, seconds * 1000); };
  if (tab === 'incidents') every(loadIncidents, 5);
  if (tab === 'monitoring' || (tab === 'rules' && sub === 'monitoring')) loadMonitoring();
  if (tab === 'monitoring') timer = setInterval(sources.refresh, 5000);
  if (tab === 'settings' || (tab === 'rules' && sub === 'alarm')) loadSettings();
  if (tab === 'settings' && sub === 'backup') backups.load();
  if (tab === 'deploy' && sub === 'overview') every(computers.load, 15);
  if (tab === 'deploy' && sub === 'groups') { teams.load(); teams.lookUp(); refreshDirectory().then(() => { stars.draw(); teams.redraw(); }); timer = setInterval(() => teams.count(true), 15000); }
  if (tab === 'deploy' && sub === 'install') { loadDeploy(); timer = setInterval(loadRecent, 15000); }
  const added = ext.loaders[tab];
  if (added) { added.load(); if (added.every) timer = setInterval(added.load, added.every * 1000); }
}

// A newer release of Notiflag (the server asks GitHub; nothing is installed automatically).
let update = null;
async function loadUpdate() {
  try { update = await api('GET', '/api/admin/update'); } catch { update = null; }
  drawUpdate();
}
function drawUpdate() {
  const shown = !!(update && update.available && update.release_url);
  $('update').hidden = !shown;
  if (!shown) return;
  const guide = meta.language === 'de' ? 'https://notiflag.de/doku/server-installation/#aktualisieren'
    : 'https://notiflag.de/en/docs/server-installation/#updating';
  $('updateGuide').textContent = fill(t('update_available', 'Version {version} available'), { version: update.available });
  $('updateGuide').href = guide;
  $('updateNotes').href = update.release_url;
}

// After an update of the server this page is the old one until it is loaded again. It only says
// so: reloading by itself would throw away what someone is typing.
let pageId = null;
function noteNewPage(m) {
  pageId = pageId || m.ui;
  $('newPage').hidden = !m.ui || m.ui === pageId;
}
async function watchPage() {
  if (document.hidden) return;
  try { noteNewPage(await api('GET', '/api/meta')); } catch { /* next round */ }
}

async function enter() {
  $('login').hidden = true;
  $('side').hidden = false;
  loadUpdate();
  try { $('who').textContent = (await api('GET', '/api/me')).username; } catch { $('who').textContent = ''; }
  try { directory = await api('GET', '/api/admin/targets'); } catch (e) { /* host targets still work */ }
  for (const p of Object.values(pickers)) p.refresh();
  await loadSettings();
  go(location.hash.slice(1), true);
  watchAlarms();
}

// keepTab: stay on the page.
async function boot(keepTab) {
  const before = meta && meta.language;
  meta = await api('GET', '/api/meta');
  noteNewPage(meta);
  // A new language: messages still on screen were written in the old one (the caller says its own after this).
  if (before && before !== meta.language) document.querySelectorAll('.msg').forEach((el) => say(el, ''));
  try { strings = await api('GET', '/api/locales/' + meta.language); } catch { strings = {}; }
  try {
    const en = meta.language === 'en' ? strings : await api('GET', '/api/locales/en');
    errorKeys = {};
    for (const [k, v] of Object.entries(en)) if (k.startsWith('err_') && typeof v === 'string') errorKeys[v] = k;
  } catch { errorKeys = {}; }
  if (meta.script && !window.Notiflag.loaded) {
    window.Notiflag.loaded = true;
    await new Promise((done) => {
      const s = document.createElement('script');
      s.src = '/ext.js'; s.onload = done; s.onerror = done;
      document.head.append(s);
    });
  }
  applyBrand();
  drawSeverity();
  if (before && before !== meta.language) { sources.redraw(); ruleSource.options($('rSource')); compose.find(); compose.bar(); ruleFrom.redraw(); ruleTrial.redraw(); ruleCheck.redraw(); ruleBar(); alarmDesk.refill(); alarmBar(); computers.redraw(); teams.redraw(); teamBar(); teams.lookUp(); }
  if (keepTab) { for (const p of Object.values(pickers)) p.refresh(); return loadSettings(); }
  if (meta.signed_in) await enter(); else showLogin();
}

document.addEventListener('DOMContentLoaded', () => {
  pickers = { incident: picker($('iTargets'), false, 'choose', false, null, () => compose.bar()), integration: picker($('gTargets'), false, true),
    rule: picker($('rTargets'), false, 'choose', false, null, () => ruleBar()),
    team: picker($('tTargets'), true, false, false, null, () => teamBar()), alarm: picker($('sAlarmTargets'), false, 'choose', false, null, () => alarmBar()),
    alarmFallback: picker($('sAlarmFallbackTargets'), false, false, false, () => {}, () => alarmBar()), offlineAdmins: picker($('sOfflineAdmins'), false, false, false, (empty) => offline.noAdmins(empty), () => { offline.draw(); setTimeout(setPages.bar); }),
    ruleSources: picker($('arSources'), false, false, true, null, () => alarmBar()), ruleTargets: picker($('arTargets'), false, 'choose', false, null, () => alarmBar()),
    ruleFallback: picker($('arFallbackTargets'), false, false, false, () => {}, () => alarmBar()) };
  alarmSteps = stepsEditor($('sAlarmSteps'), $('sAlarmStepAdd'), alarmBar);
  alarmRules = ruleList({ box: $('alarmRules'), tools: $('alarmRulesTools'), io: $('alarmIo'), ioButton: $('alarmIoOpen'), base: '/api/admin/alarm/rules', draw: drawAlarmRule, folderList: 'arFolders',
    empty: () => t('no_rules', 'No rules yet. “New rule” creates the first one.'),
    text: (r) => [r.name, r.folder || '', r.title || '', r.message || '', ...alarmRuleTargets(r), ...alarmRuleTargets(r).map(targetLabel)].join(' '),
    name: (r) => r.name, editing: () => alarmDesk.id(), reset: () => alarmDesk.reset(), changed: () => alarmDesk.follow(), show: (id) => alarmDesk.show(id) });
  monitoringRules = ruleList({ box: $('rules'), tools: $('rulesTools'), io: $('rulesIo'), ioButton: $('rulesIoOpen'), base: '/api/admin/rules', draw: drawMonitoringRule, folderList: 'rFolders',
    empty: () => t('no_rules', 'No rules yet. “New rule” creates the first one.'),
    sources: true, text: (r) => [r.name || '', ruleSource.name(r.source), r.pattern, r.folder || '', r.title, r.message, ...r.targets, ...r.targets.map(targetLabel)].join(' '),
    name: (r) => r.name || r.pattern, editing: () => monitoringDesk.id(), reset: () => monitoringDesk.reset(), changed: () => { monitoringDesk.follow(); sources.redrawCards(); }, show: (id) => monitoringDesk.show(id) });
  ruleSteps = stepsEditor($('arSteps'), $('arStepAdd'), alarmBar);
  drafts.mark('alarmRule', 'rule', 'integration', 'team', 'incident');
  monitoringDesk = ruleDesk({ desk: 'ruleDesk', list: () => monitoringRules, msg: 'ruleMsg', draft: () => 'rule', newButton: 'ruleNew', field: 'rPattern',
    fill: fillRule, read: readRule, bar: ruleBar, again: () => ruleTrial.run() });
  alarmDesk = ruleDesk({ desk: 'alarmDesk', list: () => alarmRules, msg: 'arMsg', draft: (id) => (id === REST ? 'standard' : 'alarmRule'), newButton: 'alarmRuleNew', field: 'arName',
    fill: fillAlarmRule, read: readAlarmRule, bar: alarmBar, rest: alarmRest, restRow: 'alarmRest', saveRest: saveStandard });
  teamDesk = ruleDesk({ desk: 'teamDesk', list: () => teams, msg: 'teamMsg', draft: () => 'team', newButton: 'teamNew', field: 'tName', fill: fillTeam, read: readTeam, bar: teamBar,
    edit: () => t('team_edit', 'Change group'), make: () => t('team_new', 'New group'),
    gone: () => t('team_gone', 'This group has been deleted meanwhile. Your entries are still here: “Create” saves them as a new group.') });
  for (const [desk, forms, bar, msg, cancel, remove] of [[teamDesk, ['teamForm'], teamBar, 'teamMsg', 'teamCancel', 'teamDelete'],
    [monitoringDesk, ['ruleForm'], ruleBar, 'ruleMsg', 'rCancel', 'rDelete'],
    [alarmDesk, ['alarmRuleForm', 'alarmStandardForm'], alarmBar, 'arMsg', 'arCancel', 'arDelete']]) {
    for (const f of forms) {
      for (const type of ['input', 'change']) $(f).addEventListener(type, () => { say(msg, ''); bar(); });
      $(f).addEventListener('submit', desk.submit);
    }
    $(cancel).addEventListener('click', desk.cancel);
    $(remove).addEventListener('click', desk.remove);
  }
  $('alarmRest').addEventListener('click', () => alarmDesk.choose(alarmRest()));
  $('arCheck').addEventListener('click', whichAlarmRule);
  $('arProbe').addEventListener('click', () => raiseTest('arWhichMsg', $('arComputer').value.trim(), $('arUser').value.trim()));
  for (const id of ['arComputer', 'arUser']) $(id).addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); whichAlarmRule(); } });
  $('sNotify').addEventListener('click', async () => { try { await Notification.requestPermission(); } catch { /* old API */ } drawNotifyState(); });
  setInterval(watchAlarms, 10000);
  setInterval(watchPage, 60000);
  document.addEventListener('visibilitychange', watchPage);
  $('newPageReload').addEventListener('click', () => location.reload());
  $('sTestModeOn').addEventListener('click', () => setTestMode(60));
  $('sTestModeOff').addEventListener('click', () => setTestMode(0));
  $('sTestRaise').addEventListener('click', () => raiseTest('testMsg', $('sTestComputer').value.trim()));
  $('sTestComputer').addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); $('sTestRaise').click(); } });
  $('testBannerEnd').addEventListener('click', async () => {
    await setTestMode(0, 'testBannerMsg');
    if ($('testBanner').hidden) $('nav').querySelector('[aria-current]').focus(); // the button is gone
  });
  // A link to another page of this web UI: like a click in the menu.
  document.addEventListener('click', (e) => {
    const link = e.target.closest('a[href^="#"]');
    if (!link || link.getAttribute('href') === '#' || e.ctrlKey || e.metaKey || e.shiftKey) return;
    e.preventDefault(); go(link.getAttribute('href').slice(1));
  });
  $('nav').addEventListener('click', (e) => { const b = e.target.closest('[data-tab]'); if (b) go(b.dataset.tab); });
  for (const bar of document.querySelectorAll('.subtabs, .topics')) bar.addEventListener('click', (e) => { const b = e.target.closest('[data-sub]'); if (b) go(here.tab + '/' + b.dataset.sub); });
  $('messageNew').addEventListener('click', compose.fresh);
  compose.init();
  stage.init();

  $('loginForm').addEventListener('submit', async (ev) => {
    ev.preventDefault();
    say('loginMsg', '');
    try {
      await api('POST', '/api/login', { username: $('user').value, password: $('pass').value });
      $('pass').value = '';
      await enter();
    } catch (e) { say('loginMsg', t('login_failed', 'Sign-in failed.')); }
  });
  $('logout').addEventListener('click', async () => { if (!mayLeave()) return; try { await api('POST', '/api/logout'); } catch { /* ignore */ } showLogin(); });

  sources.init();

  $('rPattern').addEventListener('input', ruleTrial.later);
  $('rSource').addEventListener('change', ruleTrial.later);

  document.addEventListener('click', async (e) => {
    const id = e.target.dataset && e.target.dataset.copy;
    if (!id) return;
    let ok = true;
    const text = commands[id] || $(id).textContent;
    try { await navigator.clipboard.writeText(text); } catch {
      // Without HTTPS browsers offer no clipboard: the old way, and the text stays selected for Ctrl+C.
      $(id).textContent = text; // all of it, also a client token hidden until now
      getSelection().selectAllChildren($(id));
      ok = document.execCommand('copy');
    }
    if (!ok) return;
    e.target.textContent = t('copied', 'Copied');
    if (id.startsWith('token')) sources.copied();
  });
  $('sEntraTest').addEventListener('click', testEntra);
  setPages.init();
  $('langUpload').addEventListener('click', uploadLanguage);
  $('logoRemove').addEventListener('click', async () => {
    try { await api('DELETE', '/api/admin/logo'); await boot(true); say('logoMsg', ''); $('sLogo').focus(); } catch (e) { say('logoMsg', e.message); }
  });

  boot().catch((e) => { document.body.append(h('pre', {}, String(e))); });
});

// ---- server not reachable (message the desktops show on their own) --------------------------
const offline = (() => {
  // Cause -> its title field, text field and the start of its standard-text keys.
  const CAUSES = {
    no_network: ['sOfflineNoNetworkTitle', 'sOfflineNoNetworkMessage', 'offline_no_network'],
    dns: ['sOfflineDnsTitle', 'sOfflineDnsMessage', 'offline_dns'],
    local_network: ['sOfflineLocalNetworkTitle', 'sOfflineLocalNetworkMessage', 'offline_local_network'],
    internet: ['sOfflineInternetTitle', 'sOfflineInternetMessage', 'offline_internet'],
    unknown: ['sOfflineTitle', 'sOfflineMessage', 'offline'],
    server_only: ['sOfflineAdminTitle', 'sOfflineAdminMessage', 'offline_admin'],
  };
  // Seconds until the n-th failed attempt, as the client waits: 5 s after the first failure,
  // 10 s after the second, … at most 60 s (client/src/offline.rs, wait_after). Each attempt itself
  // may take up to 45 s more when the network swallows it.
  const untilAttempt = (n) => { let s = 0; for (let i = 1; i < n; i += 1) s += Math.min(i * 5, 60); return s; };
  const hhmm = () => new Date().toLocaleTimeString(meta.language || undefined, { hour: '2-digit', minute: '2-digit' });
  let chosen = 'no_network'; // the cause whose texts are open
  function choose(cause) { chosen = cause; draw(); }

  // What the causes need to be told apart, as the client decides it (client/src/offline.rs, cause):
  // DNS a target by address and one by name, the networks a target there, "only the server" any target.
  // Without targets there is only "no network" and "unknown".
  const byAddress = (target) => {
    const host = target.replace(/^https?:\/\//i, '').split(/[/?#]/)[0].split('@').pop();
    return host.startsWith('[') || /^\d{1,3}(\.\d{1,3}){3}(:\d+)?$/.test(host);
  };
  function needs() {
    const good = typed().filter((c) => validTarget(c.target));
    const address = good.some((c) => byAddress(c.target)), name = good.some((c) => !byAddress(c.target));
    return {
      no_network: '',
      dns: address && name ? '' : t('offline_needs_dns', 'Needs a target with an IP address and one with a name'),
      local_network: good.some((c) => c.scope === 'local') ? '' : t('offline_needs_local', 'Needs a local target'),
      internet: good.some((c) => c.scope === 'external') ? '' : t('offline_needs_external', 'Needs an external target'),
      server_only: good.length ? '' : t('offline_needs_any', 'Needs at least one target'),
      unknown: good.length ? t('offline_never_unknown', 'Does not occur, as there are targets') : '',
    };
  }

  function draw() {
    const on = $('sOfflineEnabled').checked, unit = $('sOfflineUnit').value, value = $('sOfflineValue');
    $('sOfflineBox').disabled = !on;
    value.min = unit === 'attempts' ? 2 : 1;
    value.max = unit === 'attempts' ? 100 : 60;
    const n = Math.max(Number(value.min), Math.min(Number(value.max), Number(value.value) || 0));
    if (unit === 'attempts') {
      const seconds = untilAttempt(n);
      const time = seconds < 120 ? fill(t('offline_seconds', '{n} seconds'), { n: seconds }) : fill(t('offline_minutes', '{n} minutes'), { n: Math.round(seconds / 60) });
      $('sOfflineEta').textContent = fill(t('offline_attempts_hint', '{count} attempts take at least {time}.'), { count: n, time });
    } else {
      // It can take a computer up to 45 seconds to notice the outage.
      $('sOfflineEta').textContent = fill(t('offline_eta_minutes', 'Appears about {from} to {to} minutes after the outage.'), { from: n, to: n + 1 });
    }

    const missing = needs(), switchedOff = off();
    const unseen = Object.keys(CAUSES).filter((c) => c !== 'unknown' && missing[c]);
    const causeName = (c) => $('sOfflineCauses').querySelector(`[data-cause="${c}"] strong`).textContent;
    const tip = unseen.length ? fill(t('offline_missing', 'Cannot be recognised yet: {causes}.'), { causes: unseen.map(causeName).join(', ') })
      : t('offline_all_found', 'With these targets every cause can be recognised.');
    if ($('sOfflineTip').textContent !== tip) $('sOfflineTip').textContent = tip;
    $('sOfflineTip').classList.toggle('good', !unseen.length);
    const admins = pickers.offlineAdmins ? pickers.offlineAdmins.peek() : [];
    for (const b of $('sOfflineCauses').children) {
      const c = b.dataset.cause;
      b.setAttribute('aria-pressed', String(c === chosen));
      b.querySelector('small').textContent = missing[c] || (switchedOff.includes(c) ? t('offline_sees_off', 'Off: shows nothing')
        : c !== 'server_only' ? t('offline_sees_all', 'All affected computers')
        : admins.length ? fill(t('offline_sees_admins', 'Only {names}'), { names: admins.map(targetLabel).join(', ') }) : '');
    }
    for (const el of document.querySelectorAll('[data-cause-box]')) el.hidden = el.dataset.causeBox !== chosen;

    // The bar for the cause chosen: own text, else the standard one of that cause.
    const sev = $('sOfflineSeverity').value, bar = $('sOfflinePreview');
    if (switchedOff.includes(chosen)) {
      bar.className = 'bar off';
      bar.replaceChildren(h('span', { class: 'text' }, t('offline_sees_off', 'Off: shows nothing')));
    } else {
      const [titleId, messageId, key] = CAUSES[chosen];
      // {since} becomes a time in the title and in the text, as on the desktops.
      const text = (id, part) => ($(id).value.trim() || t(key + part, '')).replaceAll('{since}', hhmm());
      bar.className = 'bar ' + sev;
      bar.replaceChildren(h('span', { class: 'text' }, barText(barLabel(sev), text(titleId, '_title_default'), text(messageId, '_message_default'))));
      if ($('sOfflineDismiss').checked) bar.append(h('span', { class: 'dismiss' }, '× ' + t('offline_dismiss_label', 'Hide')));
    }
    drawNobody();
  }
  // Without admin recipients nobody hears that only this server is down: said at the field and in the
  // list of causes. Saving stays possible.
  let nobody = false;
  function drawNobody() {
    const shown = nobody && $('sOfflineEnabled').checked && !off().includes('server_only');
    for (const id of ['sOfflineNobody', 'sOfflineNobodyShort']) $(id).hidden = !shown;
  }
  const noAdmins = (empty) => { nobody = empty; drawNobody(); };
  // One box per cause; the settings keep the ones switched off.
  const causeBoxes = [...document.querySelectorAll('[data-offline-cause]')];
  const causes = () => causeBoxes.map((b) => [b.dataset.offlineCause, !b.checked]);
  const off = () => causes().filter(([, isOff]) => isOff).map(([c]) => c);
  const setOff = (list) => { for (const b of causeBoxes) b.checked = !list.includes(b.dataset.offlineCause); };

  // The targets: as many rows as there are, at most five; empty rows are not saved.
  let rows = [], drawnIn = '';
  const names = (r, i) => {
    const say_ = (el, key, text) => el.setAttribute('aria-label', fill(t(key, text), { n: i + 1 }));
    say_(r.name, 'offline_check_name', 'Name of target {n}'); say_(r.target, 'offline_check_target', 'Target {n}');
    say_(r.scope, 'offline_scope', 'Kind of target {n}'); say_(r.drop, 'offline_check_remove', 'Remove target {n}');
  };
  // What is wrong stands right below the row.
  const markRow = (r, text) => {
    r.error.textContent = text;
    r.error.hidden = !text;
    if (text) { r.target.setAttribute('aria-invalid', 'true'); r.target.setAttribute('aria-describedby', r.error.id); }
    else { r.target.removeAttribute('aria-invalid'); r.target.removeAttribute('aria-describedby'); }
  };
  let seq = 0;
  function addRow(c) {
    const local = c.scope !== 'external';
    const name = h('input', { maxlength: 40, placeholder: local ? t('offline_check_name_ph', 'Name, e.g. domain controller') : t('offline_check_name_ph2', 'Name, e.g. Internet') });
    const target = h('input', { maxlength: 300, placeholder: local ? 'dc01.example.local:445' : '8.8.8.8:443' });
    const scope = h('select', {}, h('option', { value: 'local' }, t('offline_scope_local', 'local')), h('option', { value: 'external' }, t('offline_scope_external', 'external')));
    const drop = h('button', { type: 'button', class: 'btn small ghost', onclick: () => {
      const at = rows.indexOf(row);
      rows.splice(at, 1); row.el.remove(); shape();
      (rows[at] || rows[at - 1] ? (rows[at] || rows[at - 1]).target : $('sOfflineAdd')).focus();
    } }, '×');
    const error = h('p', { class: 'msg bad', id: 'offlineCheckError' + (seq += 1), hidden: '' });
    name.value = c.name || ''; target.value = c.target || ''; scope.value = local ? 'local' : 'external';
    const row = { name, target, scope, drop, error, el: h('div', { class: 'checkrow' }, name, target, scope, drop, error) };
    for (const el of [name, target]) el.addEventListener('input', () => markRow(row, ''));
    rows.push(row);
    $('sOfflineChecks').append(row.el);
    return row;
  }
  function shape() {
    rows.forEach(names);
    $('sOfflineAdd').hidden = rows.length >= 5;
    draw();
  }
  function setChecks(list) {
    // Nothing new: the rows stay, and with them the focus.
    if (drawnIn === meta.language && rows.length === list.length && JSON.stringify(typed()) === JSON.stringify(list.map(({ name, target, scope }) => ({ name, target, scope })))) {
      return rows.forEach((r) => markRow(r, ''));
    }
    drawnIn = meta.language; rows = [];
    $('sOfflineChecks').replaceChildren();
    list.forEach(addRow);
    shape();
  }
  // The same rule as the server (offline_target in lib.rs): host:port, [IPv6]:port or a web address.
  const validTarget = (raw) => {
    if (!raw || raw.length > 300 || /\s/.test(raw)) return false;
    const web = raw.match(/^https?:\/\/([^/?#]*)/i);
    if (web) { const host = web[1].split('@').pop(); return host !== '' && !host.startsWith(':'); }
    const m = raw.match(/^(.*):(\d{1,5})$/);
    if (!m || Number(m[2]) < 1 || Number(m[2]) > 65535) return false;
    const v6 = m[1].match(/^\[([0-9a-f:.]+)\]$/i);
    return v6 ? v6[1].includes(':') : /^[a-z0-9_][a-z0-9._-]*$/i.test(m[1]);
  };
  const entered = (r) => ({ name: r.name.value.trim(), target: r.target.value.trim(), scope: r.scope.value });
  // The targets as they stand, also wrong ones, without empty rows.
  const typed = () => rows.map(entered).filter((c) => c.name || c.target);
  // Marks every wrong target and returns their fields.
  const check = () => rows.filter((r) => {
    const c = entered(r), bad = (c.name || c.target) && !validTarget(c.target);
    markRow(r, bad ? t('err_offline_check_target', 'A cross-check target must be host:port or a web address starting with http:// or https://') : '');
    return bad;
  }).map((r) => r.target);

  for (const type of ['input', 'change']) $('sOfflineEnabled').form.addEventListener(type, draw);
  $('sOfflineCauses').addEventListener('click', (e) => { const b = e.target.closest('[data-cause]'); if (b) choose(b.dataset.cause); });
  // The first target is a local one, the second an external one, unless there is one already.
  $('sOfflineAdd').addEventListener('click', () => {
    const has = (scope) => rows.some((r) => r.scope.value === scope);
    const row = addRow({ scope: has('local') && !has('external') ? 'external' : 'local' });
    shape(); row.name.focus();
  });
  return { draw, choose, untilAttempt, typed, check, setChecks, setOff, off, causes, noAdmins };
})();

// ---- computers that stopped reporting -----------------------------------------------------
// A quiet line on the start page that leads to the list on the Computers page; no red, no sound: often
// it is simply the end of the working day.
const overdue = (() => {
  let data = null, fetched = 0;
  const hhmm = (ts) => new Date(ts * 1000).toLocaleTimeString(meta.language || undefined, { hour: '2-digit', minute: '2-digit' });
  async function get() {
    data = await api('GET', '/api/admin/overdue');
    fetched = Date.now();
    return data;
  }
  // "12 computers have not reported since 10:31" – with a time only when they went quiet together.
  function sentence(d) {
    const n = d.computers.length, times = d.computers.map((c) => c.last_seen);
    const first = Math.min(...times), last = Math.max(...times);
    return last - first <= 900 ? fill(t('overdue_note_since', '{count} computers have not reported since {time}', n), { count: n, time: hhmm(first) })
      : fill(t('overdue_note', '{count} computers have stopped reporting', n), { count: n });
  }
  // The start page asks at most every 30 seconds (it refreshes every 5).
  async function note() {
    if (Date.now() - fetched < 30000 && data) return drawNote();
    try { await get(); } catch { return; }
    drawNote();
  }
  function drawNote() {
    const el = $('overdueNote');
    el.hidden = !data.computers.length;
    if (!el.hidden && el.dataset.text !== sentence(data)) { // the same again would take the focus from its button
      el.dataset.text = sentence(data);
      el.replaceChildren(sentence(data) + ' \u00b7 ', h('button', { type: 'button', onclick: () => {
        if (go('deploy/overview')) computers.show('overdue');
      } }, t('overdue_show', 'Show list')));
    }
  }
  return { note, get };
})();

// ---- backups ------------------------------------------------------------------------------
// Downloads are always encrypted with a password; restoring goes check → preview → restore.
const backups = (() => {
  let info = { min_password: 10, max_mb: 512, keep: 7, dir: '' };
  let pending = null;
  const size = (n) => (n >= 1048576 ? (n / 1048576).toFixed(1) + ' MB' : Math.max(1, Math.round(n / 1024)) + ' KB');
  const kindText = (k) => t('backup_kind_' + k.replace('-', '_'), k);
  // A password for a download, from the two fields; null (with a message) when it does not fit.
  function password(msg) {
    const a = $('bkPassword').value, b = $('bkPassword2').value;
    if (!a) { say(msg, t('backup_password_first', 'Enter a password for the backup first: downloads are always encrypted.')); $('bkPassword').focus(); return null; }
    if ([...a].length < info.min_password) { say(msg, translateError('The password needs at least 10 characters')); return null; }
    if (a !== b) { say(msg, t('backup_password_mismatch', 'The two passwords differ.')); $('bkPassword2').focus(); return null; }
    return a;
  }
  async function download(name, msg) {
    const pw = password(msg);
    if (pw == null) return;
    say(msg, t('backup_working', 'One moment…'), true);
    try {
      const res = await fetch('/api/admin/backup/download', { method: 'POST', credentials: 'same-origin',
        headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(name ? { password: pw, name } : { password: pw }) });
      if (!res.ok) throw Object.assign(new Error(translateError(await res.text())), { status: res.status });
      const file = /filename="([^"]+)"/.exec(res.headers.get('Content-Disposition') || '');
      const a = h('a', { href: URL.createObjectURL(await res.blob()), download: file ? file[1] : 'notiflag-backup.nfbackup' });
      document.body.append(a); a.click(); a.remove();
      setTimeout(() => URL.revokeObjectURL(a.href), 10000);
      say(msg, t('backup_downloaded', 'Backup downloaded. Keep the password safe: without it the backup cannot be opened.'), true);
    } catch (e) { alertError(e); say(msg, e.message); }
  }
  function drawList(files) {
    const row = (f) => h('tr', {},
      h('td', {}, when(f.created_at)), h('td', {}, kindText(f.kind)), h('td', {}, size(f.size)),
      h('td', {}, h('div', { class: 'acts' },
        h('button', { type: 'button', class: 'btn ghost small', onclick: () => download(f.name, 'bkListMsg') }, t('backup_download_short', 'Download')),
        h('button', { type: 'button', class: 'btn ghost small', onclick: () => check(() => api('POST', '/api/admin/backups/' + encodeURIComponent(f.name) + '/check'), 'bkListMsg') }, t('backup_restore', 'Restore')),
        h('button', { type: 'button', class: 'btn small danger', onclick: () => remove(f) }, t('delete', 'Delete')))));
    $('bkList').replaceChildren(...(files.length ? files.map(row)
      : [h('tr', {}, h('td', { colspan: 4, class: 'hint' }, t('backup_none', 'No backups on the server yet.')))]));
  }
  async function load() {
    try { info = await api('GET', '/api/admin/backups'); } catch (e) { alertError(e); return say('bkListMsg', e.message); }
    $('bkPasswordHint').textContent = fill(t('backup_password_hint', 'At least {min} characters. The password cannot be recovered: without it the backup is useless.'), { min: info.min_password });
    // The folder as code: a path, not text to translate.
    const [before, after] = t('backup_auto_hint', 'Once a day the server saves a backup in {dir}, not encrypted, like the database next to it. Before every restore the state at that moment is saved as well.').split('{dir}');
    $('bkAutoHint').replaceChildren(before, h('code', {}, info.dir), after ?? '');
    drawList(info.files);
  }
  async function remove(f) {
    if (!confirm(fill(t('backup_delete_confirm', 'Delete the backup of {date}?'), { date: when(f.created_at) }))) return;
    try { await api('DELETE', '/api/admin/backups/' + encodeURIComponent(f.name)); say('bkListMsg', ''); } catch (e) { say('bkListMsg', e.message); }
    load();
  }
  const COUNTS = ['incidents', 'alarm_rules', 'rules', 'integrations', 'teams', 'clients', 'customers'];
  const countText = (k) => ({
    incidents: t('backup_count_incidents', 'Messages'), alarm_rules: t('backup_count_alarm_rules', 'Silent alarm rules'),
    rules: t('backup_count_rules', 'Monitoring rules'), integrations: t('backup_count_integrations', 'Sources'),
    teams: t('backup_count_teams', 'Notification groups'), clients: t('backup_count_clients', 'Computers'),
    customers: t('backup_count_customers', 'Customers'),
  })[k];
  function drawPreview(d, msg) {
    pending = d;
    const b = d.backup;
    const rows = COUNTS.filter((k) => k in d.counts || k in d.current).map((k) => h('tr', {},
      h('td', {}, countText(k)), h('td', {}, String(d.counts[k] ?? '–')), h('td', {}, String(d.current[k] ?? '–'))));
    const go = h('button', { type: 'button', class: 'btn danger', onclick: () => restore(msg) }, t('backup_restore_now', 'Replace all data with this backup'));
    const cancel = h('button', { type: 'button', class: 'btn ghost', onclick: () => { pending = null; $('bkPreview').hidden = true; say(msg, ''); } }, t('cancel', 'Cancel'));
    $('bkPreview').replaceChildren(
      h('p', { class: 'hint' }, fill(t('backup_preview_from', 'Backup of {date} from "{name}", version {version}.'), { date: when(b.created_at), name: b.name, version: b.version })),
      h('div', { class: 'table' }, h('table', {},
        h('thead', {}, h('tr', {}, h('th', {}), h('th', {}, t('backup_in_backup', 'In the backup')), h('th', {}, t('backup_current', 'Now')))),
        h('tbody', {}, ...rows))),
      h('div', { class: 'acts', style: 'margin-top:12px' }, go, cancel));
    $('bkPreview').hidden = false;
    $('bkPreview').scrollIntoView({ block: 'nearest' });
  }
  async function check(ask, msg) {
    say(msg, t('backup_working', 'One moment…'), true);
    try {
      const d = await ask();
      say('bkListMsg', ''); say('bkRestoreMsg', '');
      drawPreview(d, 'bkRestoreMsg');
    } catch (e) {
      alertError(e);
      say(msg, e.status === 413 ? fill(t('backup_too_large', 'The file is larger than {max} MB (BACKUP_MAX_MB).'), { max: info.max_mb }) : e.message);
    }
  }
  function checkFile() {
    const f = $('bkFile').files[0];
    if (!f) return say('bkRestoreMsg', t('backup_file_first', 'Choose a backup file first.'));
    const pw = $('bkRestorePassword').value;
    check(async () => {
      const res = await fetch('/api/admin/backup/check', { method: 'POST', credentials: 'same-origin', body: f,
        headers: pw ? { 'X-Backup-Password': btoa(String.fromCharCode(...new TextEncoder().encode(pw))) } : {} });
      const text = await res.text();
      if (!res.ok) throw Object.assign(new Error(translateError(text) || res.statusText), { status: res.status });
      return JSON.parse(text);
    }, 'bkRestoreMsg');
  }
  async function restore(msg) {
    if (!pending) return;
    if (!confirm(t('backup_restore_confirm', 'Replace all data of this server with this backup? The current state is saved on the server first.'))) return;
    say(msg, t('backup_working', 'One moment…'), true);
    try {
      const d = await api('POST', '/api/admin/backup/restore', { token: pending.token });
      pending = null; $('bkPreview').hidden = true; $('bkFile').value = ''; $('bkRestorePassword').value = '';
      // Settings, language and everything else may have changed.
      meta = await api('GET', '/api/meta');
      await loadSettings(true);
      await load();
      say(msg, fill(t('backup_restored', 'Restored. The state before is saved on the server as backup of {date}.'), { date: when(d.saved.created_at) }), true);
    } catch (e) { alertError(e); say(msg, e.message); }
  }
  $('bkDownload').addEventListener('click', () => download(null, 'bkMsg'));
  $('bkCheck').addEventListener('click', checkFile);
  $('bkNow').addEventListener('click', async () => {
    try {
      const d = await api('POST', '/api/admin/backups');
      say('bkListMsg', fill(t('backup_saved', 'Backup saved on the server ({size}).'), { size: size(d.file.size) }), true);
    } catch (e) { alertError(e); say('bkListMsg', e.message); }
    load();
  });
  return { load };
})();

// ---- add-on API -------------------------------------------------------------------------
// An add-on served as /ext.js calls Notiflag.extend({...}):
//   tab:   { id, label, render(section), load(), every }   adds a page to the navigation
//   kinds: [{ kind, label, options(), placeholder, labelFor(value) }]   extra recipient kinds
//          editor(id): { el, read(), clear(), refresh() }   own fields instead of the text field; read() returns
//          the value, '' when nothing was entered, or throws an Error with the text to show
//   incidentMeta(incident): [text, ...]   extra details under a message
// Texts: Notiflag.t(key) from the add-on's language files (Extension::locales), fill(text, {name: value}).
window.Notiflag = {
  h, t, fill, api, when, say, $,
  meta: () => meta,
  directory: () => directory,
  refreshDirectory: () => refreshDirectory(),
  extend(spec) {
    if (spec.kinds) ext.kinds.push(...spec.kinds);
    if (spec.incidentMeta) ext.meta.push(spec.incidentMeta);
    if (spec.tab) {
      const tab = spec.tab;
      const section = h('section', { id: 'tab-' + tab.id, hidden: '' });
      document.querySelector('main').insertBefore(section, $('tab-deploy'));
      $('nav').insertBefore(h('button', { 'data-tab': tab.id }, tab.label), $('nav').querySelector('[data-tab="deploy"]'));
      TABS.push(tab.id);
      ext.loaders[tab.id] = tab;
      tab.render(section);
    }
    for (const p of Object.values(pickers)) p.refresh();
  },
};

