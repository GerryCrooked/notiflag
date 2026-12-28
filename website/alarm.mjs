// Landing page of the silent alarm (/stiller-alarm/, /en/silent-alarm/). The four subdomains
// stilleralarm., stiller-alarm., silentalarm. and silent-alarm.notiflag.de redirect to it.
// How the alarm behaves is described in docs/{de,en}/: keep both in step.
import { X, styles, header, footer } from './theme.mjs';

export const ALARM = {
  de: { url: '/stiller-alarm/', slug: 'stiller-alarm', doc: '/doku/stiller-alarm/', og: ['https://notiflag.de/wp-content/uploads/2026/11/og-alarm-de.png', 113] },
  en: { url: '/en/silent-alarm/', slug: 'silent-alarm', doc: '/en/docs/silent-alarm/', og: ['https://notiflag.de/wp-content/uploads/2026/11/og-alarm-en.png', 114] },
};

const T = {
  de: {
    title: 'Stiller Alarm', seo: 'Stiller Alarm per Tastenkombination am PC – Notiflag',
    desc: 'Hilfe holen, ohne dass es jemand merkt: Ein Tastendruck am Empfang alarmiert die Kollegen am PC, mit Eskalation und Probealarm. Bis 10 PCs kostenlos.',
    h1: 'Hilfe holen, ohne dass es jemand merkt.',
    lede: 'Dein Gegenüber wird laut und kommt näher. Zum Telefon greifen? Würde alles nur schlimmer machen. Wird es am Arbeitsplatz mal brenzlig, drückst du einfach eine Tastenkombination. Deine Kollegen sehen sofort, wer an welchem PC Hilfe braucht. An deinem PC passiert nichts: kein Fenster, kein Ton.',
    setup: 'So richtest du ihn ein', facts: 'In Notiflag enthalten, bis 10 PCs kostenlos. Selbst gehostet, keine Cloud. Windows 10/11.',
    try: 'Probier es aus: Unten siehst du Annas PC am Empfang, ganz oben die Leiste ihrer Kollegen.',
    keys: ['Strg', 'Alt', 'Umschalt', 'H'], keysAria: 'Tastenkombination Strg, Alt, Umschalt und H',
    sev: 'Stiller Alarm', txt: 'Stiller Alarm von anna an PC-EMPFANG-01', taker: 'maier (PC-HAUS-01) kümmert sich', clear: 'Entwarnung', win: 'Terminkalender', pc: 'PC-EMPFANG-01',
    deskAria: 'Annas PC am Empfang: ein Terminkalender, sonst nichts. Hier ändert sich auch nach dem Auslösen nichts.',
    sim: {
      idle: ['Alarm auslösen', 'Noch ist nichts passiert. Drück den Knopf oder die Tasten oben.', ''],
      alarm: ['Ich kümmere mich', 'Annas Bildschirm bleibt, wie er ist. Bei den Kollegen steht der Alarm oben in der Leiste. Klick ihn an, um zu übernehmen.', 'Klicken: Ich kümmere mich'],
      claimed: ['Entwarnung senden', 'Jetzt sehen alle Empfänger, wer unterwegs ist. Anna sieht davon nichts. Wer vor Ort war, gibt selbst Entwarnung.', 'Klicken: Entwarnung senden'],
      ok: ['Noch einmal', 'Entwarnung. Die Leiste zeigt das kurz in Grün und verschwindet dann.', ''],
    },
    stepsH: 'So läuft ein stiller Alarm ab.', stepsP: 'Vier Schritte, und nur der erste passiert am Empfang.',
    steps: [['Drücken', 'Du drückst die festgelegte Tastenkombination, auf Wunsch zweimal. Dein PC meldet Benutzer und Computer an euren Notiflag-Server und zeigt selbst nichts an.'],
      ['Melden', 'Die gewählten Empfänger sehen eine violette Meldung, zum Beispiel Empfang und Haustechnik. Sie bleibt stehen, auch über Vollbildfenstern und neben anderen Meldungen.'],
      ['Übernehmen', 'Ein Klick auf die Leiste: „Ich kümmere mich“. Alle Empfänger sehen, wer unterwegs ist, und niemand läuft doppelt. Die Eskalation endet.'],
      ['Entwarnen', 'Wegklicken geht nicht. Der Alarm endet, wenn die Person vor Ort oder ein Admin Entwarnung gibt. Bleibt sie fünf Minuten aus, geht der Alarm wieder an alle.']],
    figs: ['Am Empfang: nichts zu sehen', 'Bei den Empfängern', 'Jemand hat übernommen'],
    escH: 'Damit kein Alarm ins Leere läuft.', escP: 'Kümmert sich niemand, erreicht der Alarm Schritt für Schritt mehr Menschen. Bis zu zehn Stufen, jede mit eigener Zeit und eigenen Empfängern.',
    esc: [['sofort', 'Empfang und Haustechnik'], ['2 min', 'zusätzlich die Praxisleitung'], ['5 min', 'zusätzlich die Verwaltung'], ['10 min', 'alle PCs']],
    escNote: 'Ein Beispiel. Sobald jemand „Ich kümmere mich“ klickt, endet die Eskalation.',
    fbH: 'Niemand online?', fbP: 'Ist keiner der Empfänger erreichbar, geht der Alarm an alle PCs oder an Ersatzempfänger, die du festlegst. Sieht ihn trotzdem niemand, steht das in der Admin-Oberfläche, und dein Dienstleister sieht es im Hub.',
    drillH: 'Üben, ohne dass jemand erschrickt.', drillP: 'Probealarme laufen durch alles: Empfänger, „Ich kümmere mich“, Ersatzempfänger und Eskalation. Im Titel steht PROBEALARM, und einen echten Alarm halten sie nie auf. Für eine Übung schaltest du den Probemodus für 60 Minuten ein. Dann üben alle mit der echten Tastenkombination.',
    drillBar: 'PROBEALARM – Stiller Alarm von anna an PC-EMPFANG-01',
    whoH: 'Wo er hilft', who: ['Anmeldung und Empfang in Praxen und Kanzleien', 'Schalter und Bürgerbüros in Verwaltungen', 'Beratungsplätze, an denen Gespräche kippen können', 'Kasse, Ausgabe und Annahme', 'Überall, wo man in der Situation nicht zum Telefon greifen kann'],
    admH: 'Für den Admin', adm: ['Standardmäßig aus. Ein Schalter in den Einstellungen, wirkt auf allen PCs in Sekunden.',
      'Tastenkombination frei wählbar. Normales Tippen und Kürzel wie Strg+C bleiben frei.',
      'Regeln nach Auslöser: Ein Alarm aus der Personalabteilung geht zum Beispiel nur an die Geschäftsleitung.',
      'Auf Terminalservern nennt der Alarm das Gerät vor der Sitzung, etwa <span class="nb">„LAPTOP-7 (über TS-01)“</span> (ab Version 0.14).',
      'Schutz vor Fehlalarmen: Sperrzeit nach einem Alarm, höchstens 5 Alarme in 10 Minuten.',
      'Mit Hub sieht dein IT-Dienstleister aktive Alarme und kann sie beenden.'], admB: 'Einrichtung in der Doku',
    honestH: 'Ehrlich gesagt: kein Notrufsystem.', honest: 'Der stille Alarm braucht Netzwerk, Server und jemanden, der auf einen Bildschirm schaut. Wer drückt, bekommt absichtlich keine Bestätigung. Er ersetzt weder Notruf noch Alarmanlage, er ergänzt eure Abläufe. Legt vorher fest, was ein Alarm bedeutet und wer nachsehen geht, und übt es.',
    priceH: 'Im Preis enthalten.', priceP: 'Der stille Alarm gehört zu Notiflag, zusammen mit den Meldungen aus deinem Monitoring. Kein Zusatzmodul, kein Aufpreis.',
    p: [['Bis 10 PCs', '0 €', 'Alle Funktionen, ohne Ablaufdatum. Quelloffen unter AGPL.'], ['Ab 11 PCs', '1 €', 'pro PC und Monat, mit Staffelpreisen ab 100 PCs.']], priceB: 'Preise ansehen', calc: 'Kosten für deine PCs ausrechnen',
    faqH: 'Fragen zum stillen Alarm', faq: [
      ['Kostet der stille Alarm extra?', 'Nein. Er gehört zu Notiflag: bis 10 PCs kostenlos, darüber gilt die normale Lizenz pro PC.'],
      ['Sieht man am auslösenden PC wirklich nichts?', 'Nein. Kein Fenster, kein Ton, und die Meldung erscheint dort auch nicht in der eigenen Leiste, selbst wenn der PC zu den Empfängern gehört. Auch wer sich kümmert, bleibt für die auslösende Person unsichtbar.'],
      ['Was passiert, wenn keiner der Empfänger online ist?', 'Dann geht der Alarm an alle PCs oder an Ersatzempfänger, je nach Einstellung. Sieht ihn trotzdem niemand, steht das in der Admin-Oberfläche, und dein Dienstleister sieht es im Hub.'],
      ['Was, wenn der Server nicht erreichbar ist?', 'Der PC versucht es etwa eine Minute lang erneut. Kommt der Alarm nicht durch, erfährt die Person das nicht. Auch deshalb ersetzt er keinen Notruf.'],
      ['Kann jemand den Alarm wegklicken?', 'Nein. Mit „Ich kümmere mich“ übernimmt man ihn. Beendet ist er erst, wenn die Person, die übernommen hat, oder ein Admin Entwarnung gibt, der Dienstleister ihn im Hub beendet oder die eingestellte Zeit abläuft.'],
      ['Was, wenn jemand aus Versehen drückt?', 'Wähle eine Kombination, die niemand zufällig drückt, oder schalte „Zweimal drücken“ ein. Einen Fehlalarm entwarnt ein Admin; wer ausgelöst hat, steht im Protokoll.'],
      ['Funktioniert das auf Terminalservern?', 'Ja. Der Alarm bleibt nur für die auslösende Person unsichtbar, auf allen ihren Geräten. Kollegen auf demselben Server sehen ihn, wenn sie Empfänger sind.'],
      ['Was ist mit Datenschutz und Betriebsrat?', 'Der Titel enthält meist den Benutzernamen, und jeder Alarm wird protokolliert. Informiere die Mitarbeitenden vorher und binde, wo vorhanden, Datenschutzbeauftragte und Betriebsrat ein. Alle Daten bleiben auf eurem eigenen Server.'],
      ['Brauche ich dafür den Hub?', 'Nein. Der stille Alarm läuft mit eurem eigenen Notiflag-Server. Mit Hub kann zusätzlich euer IT-Dienstleister aktive Alarme sehen und beenden.']],
    faqAll: 'Alle Einstellungen und Grenzen in der Doku',
    endH: 'Einmal einrichten. Üben. Hoffentlich nie brauchen.', endP: 'In etwa 15 Minuten läuft dein Testserver. Der stille Alarm ist dabei.', endB: 'Zum Schnellstart', ask: 'Fragen zum Einsatz bei euch?', mail: 'Stiller%20Alarm%20mit%20Notiflag',
  },
  en: {
    title: 'Silent alarm', seo: 'Silent alarm by hotkey on Windows PCs – Notiflag',
    desc: 'Call for help without anyone noticing: one key combination at the front desk alerts colleagues on their PCs, with escalation and drills. Free up to 10 PCs.',
    h1: 'Call for help without anyone noticing.',
    lede: 'The person across from you gets loud and comes closer. Reach for the phone? That would only make it worse. When things turn tense at work, you just press a key combination. Your colleagues see at once who needs help at which PC. Nothing happens on your PC: no window, no sound.',
    setup: 'How to set it up', facts: 'Part of Notiflag, free up to 10 PCs. Self-hosted, no cloud. Windows 10/11.',
    try: 'Try it: below is Anna’s PC at reception, at the very top the bar her colleagues see.',
    keys: ['Ctrl', 'Alt', 'Shift', 'H'], keysAria: 'Key combination Ctrl, Alt, Shift and H',
    sev: 'Silent alarm', txt: 'Silent alarm from anna at PC-RECEPTION-01', taker: 'maier (PC-FAC-01) is on it', clear: 'All clear', win: 'Appointments', pc: 'PC-RECEPTION-01',
    deskAria: 'Anna’s PC at reception: an appointment calendar, nothing else. Nothing changes here after the alarm is raised either.',
    sim: {
      idle: ['Raise the alarm', 'Nothing has happened yet. Press the button, or the keys above.', ''],
      alarm: ['I’ll take care of it', 'Anna’s screen stays as it is. Her colleagues see the alarm in the bar at the top. Click it to take it.', 'Click: I’ll take care of it'],
      claimed: ['Send all-clear', 'Now every recipient sees who is on the way. Anna sees none of it. Whoever was on site gives the all-clear themselves.', 'Click: send all-clear'],
      ok: ['Once more', 'All clear. The bar shows it in green for a moment, then disappears.', ''],
    },
    stepsH: 'How a silent alarm works.', stepsP: 'Four steps, and only the first one happens at the front desk.',
    steps: [['Press', 'You press the chosen key combination, twice if you like. Your PC sends the user and computer to your Notiflag server and shows nothing itself.'],
      ['Notify', 'The chosen recipients see a violet message, for example reception and facilities. It stays put, even over full-screen windows and next to other messages.'],
      ['Take it', 'One click on the bar: “I’ll take care of it”. Every recipient sees who is on the way, so nobody runs twice. Escalation ends.'],
      ['All clear', 'It cannot be dismissed. The alarm ends when the person on site or an admin gives the all-clear. If none follows within five minutes, the alarm goes out to everyone again.']],
    figs: ['At reception: nothing to see', 'On the recipients’ PCs', 'Someone has taken it'],
    escH: 'So no alarm goes unheard.', escP: 'While nobody takes care of it, the alarm reaches more people step by step. Up to ten steps, each with its own time and recipients.',
    esc: [['at once', 'Reception and facilities'], ['2 min', 'plus the practice manager'], ['5 min', 'plus administration'], ['10 min', 'every PC']],
    escNote: 'An example. As soon as someone clicks “I’ll take care of it”, escalation ends.',
    fbH: 'Nobody online?', fbP: 'If none of the recipients can be reached, the alarm goes to every PC or to fallback recipients you choose. If still nobody sees it, the admin interface says so and your service provider sees it in the hub.',
    drillH: 'Practise without scaring anyone.', drillP: 'Test alarms run through everything: recipients, “I’ll take care of it”, fallback recipients and escalation. Their title says TEST ALARM, and they never hold up a real alarm. For a drill, switch on test mode for 60 minutes. Everyone then practises with the real key combination.',
    drillBar: 'TEST ALARM – Silent alarm from anna at PC-RECEPTION-01',
    whoH: 'Where it helps', who: ['Reception and front desks in practices and law firms', 'Counters and citizen offices in public administration', 'Counselling desks where conversations can turn', 'Tills, pick-up and drop-off points', 'Anywhere reaching for the phone is not an option'],
    admH: 'For the admin', adm: ['Off by default. One switch in the settings, applied to every PC within seconds.',
      'Choose the key combination. Normal typing and shortcuts such as Ctrl+C keep working.',
      'Rules by who raises it: an alarm from HR goes only to the management, for example.',
      'On terminal servers the alarm names the computer in front of the session, such as <span class="nb">“LAPTOP-7 (via TS-01)”</span> (from version 0.14).',
      'Guard against false alarms: a cooldown after each alarm, at most 5 alarms in 10 minutes.',
      'With the hub, your IT service provider sees active alarms and can end them.'], admB: 'Setup in the docs',
    honestH: 'To be clear: not an emergency call system.', honest: 'The silent alarm needs the network, the server and someone looking at a screen. Whoever presses gets no confirmation, on purpose. It replaces neither emergency calls nor an alarm system; it adds to your procedures. Agree beforehand what an alarm means and who goes to check, and practise it.',
    priceH: 'Included in the price.', priceP: 'The silent alarm is part of Notiflag, together with the messages from your monitoring. No add-on, no surcharge.',
    p: [['Up to 10 PCs', '€0', 'All features, no expiry. Open source under AGPL.'], ['From 11 PCs', '€1', 'per PC and month, with volume pricing from 100 PCs.']], priceB: 'See pricing', calc: 'Work out the cost for your PCs',
    faqH: 'Questions about the silent alarm', faq: [
      ['Does the silent alarm cost extra?', 'No. It is part of Notiflag: free up to 10 PCs, above that the normal per-PC license applies.'],
      ['Is there really nothing on the PC that raised it?', 'Nothing. No window, no sound, and the message does not appear in its own bar either, even if that PC is among the recipients. Who takes care of it stays invisible to the person who raised it, too.'],
      ['What if none of the recipients is online?', 'Then the alarm goes to every PC or to fallback recipients, depending on the setting. If still nobody sees it, the admin interface says so and your service provider sees it in the hub.'],
      ['What if the server cannot be reached?', 'The PC retries for about a minute. If the alarm does not get through, the person is not told. That is one more reason it does not replace an emergency call.'],
      ['Can someone dismiss the alarm?', 'No. With “I’ll take care of it” you take it. It ends only when the person who took it or an admin gives the all-clear, the service provider ends it in the hub, or the configured time runs out.'],
      ['What if someone presses it by accident?', 'Pick a combination nobody presses by chance, or switch on “press twice”. An admin gives the all-clear for a false alarm; the log shows who raised it.'],
      ['Does it work on terminal servers?', 'Yes. The alarm stays invisible only to the person who raised it, on all their devices. Colleagues on the same server see it if they are recipients.'],
      ['What about data protection and works councils?', 'The title usually contains the user name, and every alarm is logged. Inform your staff beforehand and, where you have them, involve your data protection officer and works council. All data stays on your own server.'],
      ['Do I need the hub for it?', 'No. The silent alarm runs on your own Notiflag server. With the hub, your IT service provider can also see and end active alarms.']],
    faqAll: 'All settings and limits in the docs',
    endH: 'Set it up once. Practise. Hope you never need it.', endP: 'Your test server is up in about 15 minutes. The silent alarm is included.', endB: 'Go to the quick start', ask: 'Questions about using it in your organisation?', mail: 'Silent%20alarm%20with%20Notiflag',
  },
};
const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/"/g, '&quot;');
const bars = (ws) => ws.map((w) => `<i style="width:${w}%"></i>`).join('');

function page(lang) {
  const t = T[lang], x = X[lang], a = ALARM[lang], o = lang === 'de' ? 'en' : 'de';
  const keys = t.keys.map((k) => `<kbd>${k}</kbd>`).join('<span aria-hidden="true">+</span>');
  const win = `<div class="win-title"><span>${t.win}</span><svg viewBox="0 0 60 12" aria-hidden="true"><path d="M2 6h9M25 2h8v8h-8zM49 2l8 8M57 2l-8 8" fill="none" stroke="currentColor" stroke-width="1.4"/></svg></div>
<div class="win-body"><div>${bars([80, 60, 72])}</div><div>${bars([92, 78, 86, 64])}</div></div>`;
  const desk = (state, pc, bar = '') => `<div class="desk${state ? '' : ' idle'}"${state ? ` data-state="${state}"` : ''}>${bar}${win}<div class="taskbar"><i></i><i></i><span>${pc}</span></div></div>`;
  const sbar = (label) => `<div class="sbar"><span class="sev">${label}</span><span class="txt">${t.txt}</span></div>`;
  const pcs = [t.pc, lang === 'de' ? 'PC-HAUS-01' : 'PC-FAC-01', lang === 'de' ? 'PC-PRAXIS-03' : 'PC-OFFICE-03'];
  const figs = [desk('', pcs[0]), desk('alarm', pcs[2], sbar(t.sev)), desk('claimed', pcs[2], sbar(t.taker))]
    .map((d, i) => `<figure>${d}<figcaption>${t.figs[i]}</figcaption></figure>`).join('\n');
  const bar = `<button class="pbar" id="sa-bar" type="button" data-state="alarm" hidden><b></b><strong>${t.txt}</strong><span></span></button>\n`;
  const ld = { '@context': 'https://schema.org', '@graph': [
    { '@type': 'WebPage', name: t.h1, description: t.desc, inLanguage: lang, url: `https://notiflag.de${a.url}`,
      about: { '@type': 'SoftwareApplication', name: 'Notiflag' }, publisher: { '@id': 'https://notiflag.de/#organization' } },
    { '@type': 'BreadcrumbList', itemListElement: [
      { '@type': 'ListItem', position: 1, name: 'Notiflag', item: `https://notiflag.de${x.home}` },
      { '@type': 'ListItem', position: 2, name: t.title, item: `https://notiflag.de${a.url}` }] },
    { '@type': 'FAQPage', inLanguage: lang, mainEntity: t.faq.map(([q, r]) => ({ '@type': 'Question', name: q, acceptedAnswer: { '@type': 'Answer', text: r } })) },
  ] };
  const sim = { ...t.sim, labels: { alarm: t.sev, claimed: t.taker, ok: t.clear } };
  return `${styles('home', 'alarm')}
${header(lang, { here: a.url, alt: ALARM[o].url, active: 'alarm', bar })}
<main id="top">
<div class="hero"><div class="wrap">
<h1>${t.h1}</h1>
<div class="half">
<div>
<p class="lede">${t.lede}</p>
<div class="btns"><a class="btn btn-primary" href="${x.quick}">${x.go}</a><a class="btn btn-ghost" href="${a.doc}">${t.setup}</a></div>
<p class="facts">${t.facts}</p>
</div>
<div class="sa-demo" id="sa-demo" data-t="${esc(JSON.stringify(sim))}">
<p style="font-size:1.12rem;font-weight:600">${t.try}</p>
<p class="keys" aria-label="${t.keysAria}">${keys}</p>
<div class="btns"><button class="btn btn-primary" id="sa-go" type="button">${t.sim.idle[0]}</button></div>
<p id="sa-status" role="status">${t.sim.idle[1]}</p>
<div role="img" aria-label="${t.deskAria}">${desk('', t.pc)}</div>
</div>
</div>
</div></div>
<div class="s" id="ablauf"><div class="wrap">
<div class="half"><h2 class="h2">${t.stepsH}</h2><p class="lede">${t.stepsP}</p></div>
<ol class="sa-steps">${t.steps.map(([h, p]) => `<li><h3>${h}</h3><p>${p}</p></li>`).join('')}</ol>
<div class="sa-figs" aria-hidden="true">
${figs}
</div>
</div></div>
<div class="s sea"><div class="wrap">
<div class="half"><h2 class="h2">${t.escH}</h2><p class="lede">${t.escP}</p></div>
<div class="sa-esc">
<div><ol>${t.esc.map(([m, w]) => `<li><span class="big">${m}</span><span>${w}</span></li>`).join('')}</ol><p class="note">${t.escNote}</p></div>
<div class="rule"><strong>${t.fbH}</strong><p>${t.fbP}</p></div>
</div>
</div></div>
<div class="s band-alarm"><div class="wrap">
<div class="half"><h2 class="h2">${t.drillH}</h2><p class="lede">${t.drillP}</p></div>
<p class="sa-drill" aria-hidden="true"><b>${t.sev}</b><strong>${t.drillBar}</strong></p>
</div></div>
<div class="aud">
<div><h2 class="h2">${t.whoH}</h2><ul>${t.who.map((l) => `<li>${l}</li>`).join('')}</ul></div>
<div class="band-blue"><h2 class="h2">${t.admH}</h2><ul>${t.adm.map((l) => `<li>${l}</li>`).join('')}</ul><div class="btns"><a class="btn btn-yel" href="${a.doc}">${t.admB}</a></div></div>
</div>
<div class="s band-ink"><div class="wrap"><div class="half"><h2 class="h2">${t.honestH}</h2><p class="lede">${t.honest}</p></div></div></div>
<div class="s sea"><div class="wrap">
<div class="half"><h2 class="h2">${t.priceH}</h2><p class="lede">${t.priceP}</p></div>
<div class="prices">${t.p.map(([h, b, p]) => `<div class="price"><h3>${h}</h3><b>${b}</b><p>${p}</p></div>`).join('')}<div class="price sa-price"><h3>${t.calc}</h3><div class="btns"><a class="btn btn-primary" href="${x.home}#preise">${t.priceB}</a></div></div></div>
</div></div>
<div class="s" id="faq"><div class="wrap">
<h2 class="h2" style="max-width:22ch">${t.faqH}</h2>
<div class="faq3">${t.faq.map(([q, r]) => `<div><h3>${q}</h3><p>${r}</p></div>`).join('')}</div>
<p><a href="${a.doc}" style="font-weight:600">${t.faqAll}</a></p>
</div></div>
<div class="s yel"><div class="wrap"><div class="half"><div style="display:grid;gap:1.25rem"><h2 class="h2">${t.endH}</h2><p class="lede">${t.endP}</p></div>
<div style="display:grid;gap:1.25rem"><div class="btns"><a class="btn btn-primary" href="${x.quick}">${t.endB}</a><a class="btn btn-ghost" href="${x.home}#preise">${t.priceB}</a></div><p>${t.ask} <a href="mailto:vertrieb@notiflag.de?subject=${t.mail}" style="color:inherit;font-weight:600">vertrieb@notiflag.de</a></p></div></div></div></div>
</main>
<script type="application/ld+json">${JSON.stringify(ld).replace(/</g, '\\u003c')}</script>
<script>
(function () {
  var demo = document.getElementById('sa-demo'), bar = document.getElementById('sa-bar'), go = document.getElementById('sa-go'), status = document.getElementById('sa-status');
  if (!demo || !bar || !go) return;
  var t = JSON.parse(demo.dataset.t), order = ['idle', 'alarm', 'claimed', 'ok'], at = 0, timer;
  function show(i) {
    clearTimeout(timer); at = i; var s = order[i];
    go.textContent = t[s][0]; status.textContent = t[s][1];
    bar.hidden = s === 'idle';
    if (s !== 'idle') { bar.dataset.state = s; bar.children[0].textContent = t.labels[s]; bar.children[2].textContent = t[s][2]; }
    bar.disabled = s === 'ok';
    if (s === 'ok') timer = setTimeout(function () { show(0); }, 6000);
  }
  function next() { show((at + 1) % order.length); }
  go.addEventListener('click', next); bar.addEventListener('click', next);
  document.addEventListener('keydown', function (e) { if (at === 0 && e.ctrlKey && e.altKey && e.shiftKey && e.code === 'KeyH') { e.preventDefault(); show(1); } });
})();
</script>
${footer(lang)}
`;
}

export const alarmPages = () => ['de', 'en'].map((lang) => {
  const t = T[lang], a = ALARM[lang];
  if (t.seo.length > 60 || t.desc.length < 120 || t.desc.length > 155) throw new Error(`alarm ${lang}: seo title ${t.seo.length}, description ${t.desc.length} characters`);
  return { html: page(lang), meta: { lang, id: 'silent-alarm', slug: a.slug, order: 1, title: t.title, seo_title: t.seo, coll: 'alarm', description: t.desc, url: a.url, file: `alarm/${lang}/${a.slug}.html`, og: a.og } };
});
