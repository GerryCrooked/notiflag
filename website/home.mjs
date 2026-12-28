// Blocks of the start pages (/, /en/). They are Brizy pages: each file in out/home/<lang>/ is the code of
// one embed block, in order. Block 6 is the footer; the page script with the shop dialogs stays in Brizy.
import { flag, SAYS, flagWord, GH, X, styles, header, footer } from './theme.mjs';

const T = {
  de: {
    h1: 'Sag es deinen Anwendern, bevor das Telefon klingelt.',
    lead: 'Notiflag zeigt Störungen und Wartungen als Leiste auf jedem Windows-PC – automatisch aus Zabbix, Checkmk, PRTG oder jedem anderen Monitoring.',
    msp: 'Für IT-Dienstleister', facts: 'Bis 10 PCs kostenlos. Selbst gehostet, keine Cloud. Windows 10/11, Server mit Docker.',
    try: 'Diese Seite hat selbst eine Leiste. Hiss eine Flagge und schau nach oben.', tryAria: 'Leiste umschalten',
    own: 'Oder schreib deine eigene Meldung', ownPh: 'Der Drucker im 2. Stock streikt.', ownGo: 'Anzeigen', ownNote: 'Nur du siehst sie. Es wird nichts gesendet.', 
    sim: { step: 'Den Satz schreibst du selbst', quote: '„{t}“', res: 'Beheben', done: 'Behoben: {t}', none: 'Keine Meldung aktiv, also ist auch keine Leiste da.', many: 'Mehrere Meldungen wechseln sich alle 7 Sekunden ab, Störungen zuerst.', green: 'Grün heißt behoben. In Notiflag bleibt das 90 Sekunden stehen, hier 6.', full: 'Fünf Meldungen reichen zum Ausprobieren. Behebe erst eine.' },
    ownType: 'Art der Meldung', active: 'Gerade aktiv',
    states: {
      error: ['U', 'Störung', 'E-Mail ist gestört. Wir arbeiten daran.', '14:02', 'Dein Monitoring meldet ein Problem', 'Deine Regel macht daraus einen Satz', 'mail*/*', '„E-Mail ist gestört. Wir arbeiten daran.“'],
      info: ['D', 'Wartung', 'Heute 18 bis 19 Uhr ist die Warenwirtschaft offline.', '08:00', 'Du planst eine Wartung', 'Den Satz schreibst du selbst', 'PC-SALES-*', '„Heute 18 bis 19 Uhr ist die Warenwirtschaft offline.“'],
      ok: ['C', 'Entwarnung', 'E-Mail läuft wieder.', '14:19', 'Dein Monitoring meldet die Erholung', 'Dieselbe Regel entwarnt', 'mail*/*', '„E-Mail läuft wieder.“'],
    },
    how: 'Monitoring rein, Klartext raus.', howP: 'Du legst den Satz einmal fest, danach läuft es von selbst. Unbekannte Alarme erscheinen erst, wenn du sie freigibst.',
    s3: 'Auf jedem PC, schneller als jeder Anruf', deskAria: 'Windows-Desktop mit Notiflag-Leiste, das maximierte Fenster ist darunter gerückt', win: 'Warenwirtschaft',
    toolsH: 'Zabbix, Checkmk, PRTG und über 20 weitere Systeme.', tools: [['zabbix', 'Zabbix', 'Medientyp zum Importieren'], ['checkmk', 'Checkmk', 'Benachrichtigungsskript'], ['prtg', 'PRTG', 'PowerShell-Skript oder HTTP-Aktion']], toolsAll: 'Alle Integrationen ansehen',
    alarm: ['Neu: stiller Alarm per Tastendruck.', 'Wird es am Empfang brenzlig, holt eine Tastenkombination unauffällig Hilfe. Die Kollegen sehen sofort, wer an welchem PC Hilfe braucht. Am auslösenden PC passiert nichts.', 'Stillen Alarm ansehen'],
    admH: 'Für den Admin im Haus', adm: ['Ein Docker-Container mit SQLite. Keine Cloud.', 'Ein MSI für alle PCs, per GPO oder Intune. Läuft auch auf Terminalservern.', 'Zielgruppen nach PC-Namen oder AD-Gruppe, OU und Benutzer.', 'Maximierte Fenster rücken zur Seite. Mehrere Monitore, hohe DPI.', 'Eigenes Logo, eigene Farben, eigene Texte.'], admB: 'Server installieren', admU: '/doku/server-installation/',
    mspH: 'Für <span class="nb">IT-Dienstleister</span>', mspL: ['Ein Hub für alle Kunden. Die Kundenserver verbinden sich ausgehend, ohne VPN oder Portfreigabe.', 'Status, PCs und aktive Meldungen aller Kunden auf einen Blick.', 'Eine Meldung an einen Kunden, an alle oder an <code>*/Buchhaltung</code>.', 'Jeder Kunde entscheidet selbst: sofort zeigen, erst freigeben oder ablehnen.'], partner: 'Partnerkonditionen anfragen', hub: 'Hub in der Doku', hubU: '/doku/dienstleister-hub/',
    priceH: 'Bis 10 PCs kostenlos.', calcQ: 'Wie viele PCs hast du?', calcA: 'Anzahl PCs',
    p: [['Bis 10 PCs', '0 €', 'Alle Funktionen, ohne Ablaufdatum. Quelloffen unter AGPL.', 'Auf GitHub'], ['Ab 11 PCs', '1 €', 'pro PC und Monat. Ab 100 PCs 0,90 €, ab 250 PCs 0,80 €, ab 500 PCs 0,70 €. Jährlich: 10 / 9 / 8 / 7 € pro PC.', 'Jetzt kaufen', 'Angebot oder Überweisung?'], ['Ab 1.000 PCs', 'Enterprise', 'Eigener Preis, Kauf auf Rechnung und Hilfe beim Einrichten.', 'Angebot anfragen'], ['Hub für IT-Dienstleister', 'Partnerpreis', 'Alle Kunden in einem Hub, zu eigenen Partnerkonditionen. Kundenserver am Hub brauchen keine eigene Lizenz.', 'Partnerkonditionen anfragen']],
    note: 'Preise netto. Gezählt werden PCs, die sich in den letzten 30 Tagen gemeldet haben, über alle Server mit demselben Schlüssel. Sind dauerhaft mehr PCs im Einsatz, wird die Lizenz automatisch aufgestockt (siehe <a href="/agb/">AGB</a>). Ohne Lizenz wird nichts gesperrt, die Admin-Oberfläche zeigt nur einen Hinweis.',
    faqH: 'Fragen', faq: [['Geht etwas in eine Cloud?', 'Nein. Nur mit Lizenzschlüssel fragt der Server alle sechs Stunden das Lizenzportal und schickt dabei Schlüssel, Version und die Zahl der PCs. Keine Benutzernamen, keine Meldungen.'], ['Welche Clients gibt es?', 'Windows 10 und 11, als EXE oder MSI. Der Server läuft unter Linux mit Docker.'], ['Mein Monitoring fehlt in der Liste.', 'Ein HTTP-POST mit Status, Host und Dienst reicht. Das kann fast jedes System.']], faqAll: 'Alle häufigen Fragen in der Doku',
    startH: 'In etwa 15 Minuten läuft dein Testserver.', startB: 'Zum Schnellstart', startG: 'Auf GitHub ansehen', cmd: 'Befehle zum Starten',
    c: { free: ['0 €', 'Alle Funktionen, ohne Ablaufdatum.'], ent: ['Enterprise', 'Eigener Preis, Kauf auf Rechnung und Hilfe beim Einrichten.'], loc: 'de-DE', eur: '{n} €', txt: 'im Monat, netto. Das sind {p} pro PC, oder {y} im Jahr.' },
  },
  en: {
    h1: 'Tell your users before the phones start ringing.',
    lead: 'Notiflag shows outages and maintenance as a bar on every Windows PC – automatically from Zabbix, Checkmk, PRTG or any other monitoring.',
    msp: 'For IT service providers', facts: 'Free up to 10 PCs. Self-hosted, no cloud. Windows 10/11, server on Docker.',
    try: 'This page has a bar of its own. Hoist a flag and look up.', tryAria: 'Switch the bar',
    own: 'Or write your own message', ownPh: 'The printer on floor 2 is on strike.', ownGo: 'Show it', ownNote: 'Only you can see it. Nothing is sent.', 
    sim: { step: 'You write the sentence yourself', quote: '“{t}”', res: 'Resolve', done: 'Resolved: {t}', none: 'No active message, so there is no bar.', many: 'Several messages take turns every 7 seconds, outages first.', green: 'Green means resolved. In Notiflag it stays for 90 seconds, here for 6.', full: 'Five messages are enough to try it out. Resolve one first.' },
    ownType: 'Type of message', active: 'Active now',
    states: {
      error: ['U', 'Outage', 'E-mail is down. We are working on it.', '14:02', 'Your monitoring reports a problem', 'Your rule turns it into a sentence', 'mail*/*', '“E-mail is down. We are working on it.”'],
      info: ['D', 'Maintenance', 'The ERP system is offline today from 6 to 7 pm.', '08:00', 'You plan maintenance', 'You write the sentence yourself', 'PC-SALES-*', '“The ERP system is offline today from 6 to 7 pm.”'],
      ok: ['C', 'All clear', 'E-mail is back.', '14:19', 'Your monitoring reports the recovery', 'The same rule gives the all-clear', 'mail*/*', '“E-mail is back.”'],
    },
    how: 'Monitoring in, plain language out.', howP: 'You write the sentence once, then it runs on its own. Unknown alerts only show up after you approve them.',
    s3: 'On every PC, faster than speed dial', deskAria: 'Windows desktop with the Notiflag bar, the maximised window has moved down below it', win: 'ERP', video: true,
    toolsH: 'Zabbix, Checkmk, PRTG and more than 20 other systems.', tools: [['zabbix', 'Zabbix', 'Media type to import'], ['checkmk', 'Checkmk', 'Notification script'], ['prtg', 'PRTG', 'PowerShell script or HTTP action']], toolsAll: 'See all integrations',
    alarm: ['New: a silent alarm at a keystroke.', 'When things turn tense at the front desk, a key combination calls for help quietly. Colleagues see at once who needs help at which PC. Nothing happens on the PC where it was pressed.', 'See the silent alarm'],
    admH: 'For the <span class="nb">in-house</span> admin', adm: ['One Docker container with SQLite. No cloud.', 'One MSI for every PC, via GPO or Intune. Works on terminal servers too.', 'Target by computer name, or by AD group, OU and user.', 'Maximised windows move aside. Multiple monitors, high DPI.', 'Your logo, your colours, your wording.'], admB: 'Install the server', admU: '/en/docs/server-installation/',
    mspH: 'For IT service providers', mspL: ['One hub for all customers. Customer servers connect outbound, no VPN or port forwarding.', 'State, PCs and active messages of every customer at a glance.', 'One message to one customer, to all, or to <code>*/Accounting</code>.', 'Each customer decides: show right away, approve first, or refuse.'], partner: 'Ask for partner terms', hub: 'The hub in the docs', hubU: '/en/docs/service-provider-hub/',
    priceH: 'Free up to 10 PCs.', calcQ: 'How many PCs do you have?', calcA: 'Number of PCs',
    p: [['Up to 10 PCs', '€0', 'All features, no expiry. Open source under AGPL.', 'On GitHub'], ['From 11 PCs', '€1', 'per PC and month. From 100 PCs €0.90, from 250 PCs €0.80, from 500 PCs €0.70. Yearly: €10 / €9 / €8 / €7 per PC.', 'Buy now', 'Need a quote or bank transfer?'], ['From 1,000 PCs', 'Enterprise', 'Custom pricing, payment by invoice and help with setup.', 'Request a quote'], ['Hub for IT service providers', 'Partner pricing', 'All customers in one hub, on dedicated partner terms. Customer servers on the hub need no license of their own.', 'Ask for partner terms']],
    note: 'Prices exclude VAT. We count PCs that checked in during the last 30 days, across all servers with the same key. If more PCs stay in use, the license is raised automatically (see <a href="/en/terms/">terms</a>). Nothing is ever blocked without a license; the admin UI only shows a notice.',
    faqH: 'Questions', faq: [['Does anything go to a cloud?', 'No. Only with a license key does the server ask the license portal, every six hours, sending the key, version and number of PCs. No user names, no messages.'], ['Which clients are there?', 'Windows 10 and 11, as EXE or MSI. The server runs on Linux with Docker.'], ['My monitoring is not listed.', 'An HTTP POST with status, host and service is enough. Almost any system can send one.']], faqAll: 'The full FAQ in the docs',
    startH: 'Your test server is up in about 15 minutes.', startB: 'Go to the quick start', startG: 'View on GitHub', cmd: 'Commands to start',
    c: { free: ['€0', 'All features, no expiry.'], ent: ['Enterprise', 'Custom pricing, payment by invoice and help with setup.'], loc: 'en-GB', eur: '€{n}', txt: 'per month, excl. VAT. That is {p} per PC, or {y} per year.' },
  },
};
const esc = (s) => s.replace(/&/g, '&amp;').replace(/"/g, '&quot;');
const MAIL = 'mailto:vertrieb@notiflag.de?subject=';

export function homeBlocks(lang) {
  const t = T[lang], x = X[lang], e = t.states.error;
  const bar = `<p class="pbar" id="pbar" data-state="error"><b>${e[1]}</b><strong>${e[2]}</strong><span>IT · ${e[3]}</span></p>\n`;
  const chip = ([k, s]) => `<button class="chip" type="button" data-s="${k}" aria-pressed="${k === 'error'}" data-v="${esc(JSON.stringify(s.slice(1)))}">${flag(s[0])}<span><strong>${s[1]}</strong>${flagWord[lang]} ${s[0]}: ${SAYS[lang][s[0]]}</span></button>`;
  const bars = (ws) => ws.map((w) => `<i style="width:${w}%"></i>`).join('');
  const step = (n, id, h) => `<h3><span class="big">${n}</span><span${id ? ` id="${id}"` : ''}>${h}</span></h3>`;
  const lic = `${MAIL}Lizenzanfrage%20Notiflag`, par = `${MAIL}Partneranfrage%20Notiflag`;
  const video = t.video ? `
<div class="wrap" style="padding-top:clamp(2rem,4vw,3.5rem)"><div class="nf-video">
<video src="https://notiflag.de/wp-content/uploads/2026/12/notiflag_en.mp4" muted loop playsinline controls preload="metadata" aria-label="Notiflag product video"></video>
<h2 class="h2">See Notiflag in action.</h2>
</div></div>
<script>(function(){var v=document.querySelector('.nf-video video');if(!v||!('IntersectionObserver' in window)||matchMedia('(prefers-reduced-motion: reduce)').matches)return;new IntersectionObserver(function(e){e.forEach(function(x){if(x.isIntersecting){var p=v.play();if(p&&p.catch)p.catch(function(){});}else{v.pause();}});},{threshold:0.4}).observe(v);})();</script>` : '';
  const card = (i, links, cls = '') => `<div class="price" data-tier="${i}">
<h3>${t.p[i][0]}</h3>
<b${i === 1 ? ' data-i18n="p2B"' : ''}>${t.p[i][1]}</b>
<p${i === 1 ? ' data-i18n="p2P"' : ''}>${t.p[i][2]}</p>
<div class="price-cta">${links}</div>
</div>`;
  return [
    `${styles('home')}
<!--LD-->
${header(lang, { here: x.home, alt: X[lang === 'de' ? 'en' : 'de'].home, bar })}`,
    `<div class="hero" id="top"><div class="wrap">
<h1>${t.h1}</h1>
<div class="half">
<div>
<p class="lede">${t.lead}</p>
<div class="btns"><a class="btn btn-primary" href="${x.quick}">${x.go}</a><a class="btn btn-ghost" href="#msp">${t.msp}</a></div>
<p class="facts">${t.facts}</p>
</div>
<div>
<p style="font-size:1.12rem;font-weight:600">${t.try}</p>
<div class="tiles" role="group" aria-label="${t.tryAria}">${Object.entries(t.states).map(chip).join('\n')}</div>
<form class="own" id="nf-own" data-t="${esc(JSON.stringify(t.sim))}"><label for="nf-msg">${t.own}</label><div><input id="nf-msg" type="text" maxlength="90" required autocomplete="off" placeholder="${t.ownPh}" aria-describedby="nf-own-note"><select id="nf-type" aria-label="${t.ownType}"><option value="error">${t.states.error[1]}</option><option value="info">${t.states.info[1]}</option></select><button class="btn btn-primary" type="submit">${t.ownGo}</button></div><small id="nf-own-note">${t.ownNote}</small></form>
<div class="live"><strong id="nf-live">${t.active}</strong><ul id="nf-list" aria-labelledby="nf-live"><li data-state="error"><b>${e[1]}</b><span>${e[2]}</span><button type="button">${t.sim.res}</button></li></ul><small id="nf-status" role="status"></small></div>
</div>
</div>
</div></div>`,
    `<div class="s" id="so"><div class="wrap">
<div class="half"><h2 class="h2">${t.how}</h2><p class="lede">${t.howP}</p></div>
<div class="flow">
<div>
<div class="step">${step(1, 'nf-t1', e[4])}<div class="term" id="term" aria-hidden="true"></div></div>
<div class="step">${step(2, 'nf-t2', e[5])}<div class="rule"><code id="nf-pat">${e[6]}</code><strong id="nf-rule">${e[7]}</strong></div></div>
</div>
<div class="step">${step(3, '', t.s3)}
<div class="desk" id="desk" data-state="error" role="img" aria-label="${t.deskAria}">
<div class="sbar"><span class="sev" id="sev">${e[1]}</span><span class="txt" id="txt">${e[2]}</span><span class="meta" id="meta">IT · ${e[3]}</span></div>
<div class="win-title"><span>${t.win}</span><svg viewBox="0 0 60 12" aria-hidden="true"><path d="M2 6h9M25 2h8v8h-8zM49 2l8 8M57 2l-8 8" fill="none" stroke="currentColor" stroke-width="1.4"/></svg></div>
<div class="win-body"><div>${bars([80, 60, 72, 50])}</div><div>${bars([92, 78, 86, 64, 90, 70])}</div></div>
<div class="taskbar"><i></i><i></i><i></i><span id="clock">${e[3]}</span></div>
</div></div>
</div>
</div>${video}</div>
<div class="s sea"><div class="wrap">
<h2 class="h2" style="max-width:22ch">${t.toolsH}</h2>
<div class="cards">${t.tools.map(([u, n, d]) => `<a class="card" href="${x.int}${u}/"><span class="big">${n}</span><small>${d}</small></a>`).join('')}</div>
<div class="tools">${['Nagios', 'Icinga', 'Alertmanager', 'Grafana', 'Uptime Kuma', 'Azure Monitor', 'Datto RMM', 'Zammad', 'curl'].map((n) => `<span class="big">${n}</span>`).join('')}<a href="${x.int}">${t.toolsAll}</a></div>
</div></div>
<div class="s band-alarm" id="alarm"><div class="wrap"><div class="half"><h2 class="h2">${t.alarm[0]}</h2><div style="display:grid;gap:1.6rem"><p class="lede">${t.alarm[1]}</p><div class="btns"><a class="btn btn-yel" href="${x.alarm}">${t.alarm[2]}</a></div></div></div></div></div>`,
    `<div class="aud">
<div id="admin"><h2 class="h2">${t.admH}</h2><ul>${t.adm.map((l) => `<li>${l}</li>`).join('')}</ul><div class="btns"><a class="btn btn-ghost" href="${t.admU}">${t.admB}</a></div></div>
<div id="msp" class="band-blue"><div class="top"><h2 class="h2" style="max-width:12ch">${t.mspH}</h2>${flag('H')}</div><ul>${t.mspL.map((l) => `<li>${l}</li>`).join('')}</ul><div class="btns"><a class="btn btn-yel" href="${par}" data-lead="partner">${t.partner}</a><a class="btn btn-white" href="${t.hubU}">${t.hub}</a></div></div>
</div>`,
    `<div class="s sea" id="preise"><div class="wrap">
<h2 class="h2">${t.priceH}</h2>
<div class="calc" id="nf-calc" data-t="${esc(JSON.stringify(t.c))}">
<div><label for="nf-n">${t.calcQ}<input id="nf-n" type="number" min="1" max="99999" value="60" inputmode="numeric"></label><input id="nf-r" type="range" min="1" max="1000" value="60" aria-label="${t.calcA}"></div>
<div role="status"><span class="big" id="nf-sum"></span><span id="nf-det"></span></div>
</div>
<div class="prices">
${card(0, `<a href="${GH}">${t.p[0][3]}</a>`)}
${card(1, `<a href="${lic}" data-buy="" data-lead="license">${t.p[1][3]}</a><a class="alt" href="${lic}" data-lead="license">${t.p[1][4]}</a>`)}
${card(2, `<a href="${lic}" data-lead="license" data-pcs="1000">${t.p[2][3]}</a>`)}
${card(3, `<a href="${par}" data-lead="partner">${t.p[3][3]}</a>`)}
</div>
<p class="note">${t.note}</p>
</div></div>`,
    `<div class="s"><div class="wrap">
<h2 class="h2">${t.faqH}</h2>
<div class="faq3">${t.faq.map(([q, a]) => `<div><h3>${q}</h3><p>${a}</p></div>`).join('')}</div>
<p><a href="${x.faq}" style="font-size:1.12rem;font-weight:600">${t.faqAll}</a></p>
</div></div>
<div class="s yel"><div class="wrap"><div class="start">
<div><p class="flagcap">${flag('P')}<span>${flagWord[lang]} P: ${SAYS[lang].P}</span></p><h2 class="h2">${t.startH}</h2><div class="btns"><a class="btn btn-primary" href="${x.quick}">${t.startB}</a><a class="btn btn-ghost" href="${GH}" rel="noopener">${t.startG}</a></div></div>
<pre tabindex="0" aria-label="${t.cmd}"><code>mkdir notiflag &amp;&amp; cd notiflag
base=${GH}/releases/latest/download
curl -fsSL -O "$base/compose.yaml" -O "$base/setup.sh"
sh setup.sh
docker compose up -d</code></pre>
</div></div></div>`,
    footer(lang, true),
  ];
}

// Runs after the page script: page bar, the three steps and the price calculator. Uses window.nf (shop tiers).
export const homeScript = `<script>
(function () {
  var $ = function (id) { return document.getElementById(id); };
  // The message bar behaves like the Windows client: several messages take turns every 7 seconds, outages first;
  // a resolved one turns green and goes away. Everything stays in this page: plain text, never sent or stored.
  var bar = $('pbar'), desk = $('desk'), own = $('nf-own'), T = JSON.parse(own.dataset.t), list = $('nf-list');
  var V = {}, msgs = [], cur = null, timer = 0, rank = { error: 0, info: 1, ok: 2 }, uid = 0;
  var put = function (el, x) { if (el.textContent !== x) el.textContent = x; };
  var fill = function (tpl, x) { return tpl.replace('{t}', function () { return x; }); };
  function time() { var d = new Date(); return ('0' + d.getHours()).slice(-2) + ':' + ('0' + d.getMinutes()).slice(-2); }
  function order() { return msgs.slice().sort(function (a, b) { return rank[a.state] - rank[b.state] || a.id - b.id; }); }
  // Also runs when the flag demo of the page script has painted the sample PC.
  function paint() {
    bar.hidden = !cur; desk.classList.toggle('idle', !cur);
    if (!cur) return;
    var label = V[cur.state][0], meta = 'IT · ' + cur.clock;
    if (bar.dataset.state !== cur.state) bar.dataset.state = cur.state;
    if (desk.dataset.state !== cur.state) desk.dataset.state = cur.state;
    put(bar.querySelector('b'), label); put(bar.querySelector('strong'), cur.text); put(bar.querySelector('span'), meta);
    put($('sev'), label); put($('txt'), cur.text); put($('meta'), meta); put($('clock'), cur.clock);
  }
  function raise(m, drop) {
    cur = m || null; paint(); clearInterval(timer);
    if (drop && cur) { bar.style.animation = 'none'; void bar.offsetWidth; bar.style.animation = 'drop .4s cubic-bezier(.2,.8,.2,1)'; }
    if (msgs.length > 1) timer = setInterval(function () { var o = order(); cur = o[(o.indexOf(cur) + 1) % o.length]; paint(); }, 7000);
  }
  function rows(note) {
    var open = order().filter(function (m) { return m.state !== 'ok'; });
    list.textContent = '';
    open.forEach(function (m) {
      var li = document.createElement('li'), b = document.createElement('b'), x = document.createElement('span'), k = document.createElement('button');
      li.dataset.state = m.state; b.textContent = V[m.state][0]; x.textContent = m.text;
      k.type = 'button'; k.textContent = T.res; k.setAttribute('aria-label', T.res + ': ' + m.text);
      k.addEventListener('click', function () { resolve(m); var f = list.querySelector('button') || $('nf-msg'); f.focus({ preventScroll: true }); });
      li.append(b, x, k); list.append(li);
    });
    put($('nf-status'), note || (open.length > 1 ? T.many : open.length || msgs.length ? '' : T.none));
  }
  function push(key, state, text, clock) {
    var m = msgs.filter(function (x) { return key && x.key === key && x.state !== 'ok'; })[0];
    if (!m) { m = { id: ++uid, key: key, state: state, text: text, clock: clock }; msgs.push(m); }
    raise(m, true); rows();
  }
  function resolve(m) {
    m.text = m.key === 'error' ? V.ok[1] : fill(T.done, m.text); m.state = 'ok'; m.clock = m.key === 'error' ? V.ok[2] : time();
    raise(m, true); rows(T.green);
    setTimeout(function () { msgs.splice(msgs.indexOf(m), 1); if (cur === m) raise(order()[0]); else raise(cur); rows(); }, 6000);
  }
  document.querySelectorAll('.chip').forEach(function (c) {
    var s = c.dataset.s, v = V[s] = JSON.parse(c.dataset.v);
    c.addEventListener('click', function () {
      if (s === 'ok') { var m = cur && cur.state !== 'ok' ? cur : order()[0]; if (m && m.state !== 'ok') resolve(m); else paint(); }
      else push(s, s, v[1], v[2]);
      $('nf-t1').textContent = v[3]; $('nf-t2').textContent = v[4]; $('nf-pat').textContent = v[5];
      $('nf-rule').textContent = s === 'ok' && cur ? fill(T.quote, cur.text) : v[6];
    });
  });
  own.addEventListener('submit', function (e) {
    e.preventDefault();
    var m = $('nf-msg').value.trim(); if (!m) return;
    if (msgs.filter(function (x) { return x.state !== 'ok'; }).length >= 5) { rows(T.full); return; }
    push('', $('nf-type').value, m, time()); $('nf-msg').value = '';
    $('nf-t2').textContent = T.step; $('nf-rule').textContent = fill(T.quote, m);
  });
  new MutationObserver(paint).observe(desk, { childList: true, characterData: true, subtree: true, attributes: true, attributeFilter: ['data-state'] });
  push('error', 'error', V.error[1], V.error[2]);
  var n = $('nf-n'), r = $('nf-r'), t = JSON.parse($('nf-calc').dataset.t), q = 60;
  var eur = function (c) { return t.eur.replace('{n}', window.nf.money(c, t.loc)); };
  function show() {
    var tier = q < 11 ? 0 : q >= window.nf.entFrom() ? 2 : 1, s, d;
    if (tier === 1) { s = eur(q * window.nf.unit(q, false)); d = t.txt.replace('{p}', eur(window.nf.unit(q, false))).replace('{y}', eur(q * window.nf.unit(q, true))); }
    else { var f = tier ? t.ent : t.free; s = f[0]; d = f[1]; }
    $('nf-sum').textContent = s; $('nf-det').textContent = d;
    document.querySelectorAll('.price').forEach(function (p) { p.classList.toggle('on', p.dataset.tier === String(tier)); });
    window.nfPcs = q;
  }
  n.addEventListener('input', function () { q = Math.max(0, parseInt(n.value, 10) || 0); r.value = q; show(); });
  r.addEventListener('input', function () { q = +r.value; n.value = q; show(); });
  document.addEventListener('nf-prices', show);
  show();
})();
</script>`;
