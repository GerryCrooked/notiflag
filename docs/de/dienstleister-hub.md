---
id: service-provider
title: Für IT-Dienstleister
seo_title: Dienstleister-Hub: viele Kunden zentral versorgen
description: Kundenserver mit dem Notiflag-Hub verbinden, Meldungen an einen, mehrere oder alle Kunden schicken, und was der Kunde dabei steuert.
lang: de
slug: dienstleister-hub
order: 12
---

# Für IT-Dienstleister

IT-Dienstleister betreiben einen zentralen **Hub** und verbinden die Notiflag-Server ihrer Kunden damit. Der Hub
ist ein eigenes, kommerzielles Produkt; die Kundenseite ist Teil jedes Notiflag-Servers.

```text
   Dienstleister                             Kunde
 ┌──────────────────────┐            ┌─────────────────────────────────────┐
 │ Hub                  │  ◄───────  │ Notiflag-Server                     │
 │  · Kundenübersicht   │   HTTPS,   │  · eigenes Verzeichnis, Branding,   │
 │  · Meldungen an      │  nur aus-  │    Monitoring, Benachrichtigungs-   │
 │    einen, mehrere    │   gehend   │    gruppen                          │
 │    oder alle Kunden  │            │  · HUB_URL + HUB_TOKEN              │
 └──────────────────────┘            │  · entscheidet: zeigen/freigeben/aus│
                                     └──────────────────┬──────────────────┘
                                                        │
                                              Arbeitsplätze des Kunden
```

Jeder Kunde behält einen vollständigen eigenen Server; er arbeitet weiter, wenn der Hub nicht erreichbar ist.

## Was der Hub kann

- **Kunden**: Kunde anlegen, zwei Zeilen (`HUB_URL`, `HUB_TOKEN`) an den Kunden übergeben. Der Kundenserver
  verbindet sich ausgehend – beim Kunden muss nichts geöffnet werden, kein VPN, keine Portfreigabe.
- **Übersicht** pro Kunde: online oder offline seit wann, Serverversion, Computer mit Client-Version und letztem
  Kontakt, aktive Meldungen, freigegebene Benachrichtigungsgruppen; dazu die Summe der Computer aller Kunden (letzte 30 Tage).
- **Meldungen an Kunden**: Empfänger *Kunde* wählen, dann den Kunden oder *Alle Kunden*, dann *Ganzer Kunde* oder eine
  der Benachrichtigungsgruppen, die der Kunde freigegeben hat. Ist der Kunde offline, steht dabei, von wann die
  Gruppen sind. Pro Meldung sieht der Dienstleister, ob sie beim Kunden angezeigt wird, auf Freigabe wartet, behoben
  oder verworfen wurde – und von wem – oder ob die Gruppe nicht freigegeben ist.
- **Muster** lassen sich ins Kundenfeld tippen und über die API verwenden: `Praxis*` für alle Kunden, deren Name so
  beginnt, `*/Buchhaltung` für diese Gruppe bei jedem Kunden, `Name/Gruppe` für eine Gruppe eines Kunden.
- **Kein versehentliches Senden**: Im Hub braucht jede Meldung, Regel und Integration einen gewählten Empfänger. *Nur
  Rechner direkt an diesem Hub* meint die eigenen Arbeitsplätze des Dienstleisters, nicht die der Kunden.
- **Zentrales Monitoring**: Integrationen und Regeln funktionieren im Hub wie in jedem Server; mit Empfänger *Kunde*
  speist ein zentrales Monitoring die Leisten der Kunden.
- **Stille Alarme** der Kunden sieht der Dienstleister mit Titel und Uhrzeit und kann sie beenden.

Der Hub ist selbst ein vollständiger Notiflag-Server (mit eigenen Arbeitsplätzen, falls gewünscht) und läuft wie
dieser mit Docker hinter einem HTTPS-Reverse-Proxy. Das Image und die Hub-Lizenz gibt es über
[notiflag.de](https://notiflag.de).

## Einen Kunden verbinden

**Beim Dienstleister** im Hub unter **Kunden → Kunde hinzufügen**: Name des Kunden, **Anlegen**. Der Hub zeigt
einmalig die zwei Zeilen für den Kunden.

**Beim Kunden** in der `.env` des Notiflag-Servers:

```dotenv
HUB_URL=https://hub.example-dienstleister.de
HUB_TOKEN=sbh_…
```

Immer beide Zeilen setzen. Fehlt eine, startet der Server nicht und sagt im Log, welche.

```bash
docker compose up -d
```

*Einstellungen* beim Kunden zeigt, ob die Verbindung steht und wann der Hub zuletzt erreicht wurde; der Hub zeigt den
Kunden als *Online*. Der Kundenserver muss `https://<hub>/api/hub/sync` erreichen.

Einen Kunden entfernen: im Hub *Löschen*. Sein Server kann sich danach nicht mehr verbinden.

## Was der Kunde steuert

*Einstellungen → Allgemein → Meldungen deines Dienstleisters*:

| Einstellung | Wirkung |
|---|---|
| *Sofort anzeigen* (Standard) | Meldungen vom Hub erscheinen sofort |
| *Zur Freigabe vorhalten* | Sie warten unter *Wartet auf Freigabe*, bis ein Admin des Kunden sie veröffentlicht |
| *Nicht annehmen* | Sie werden ignoriert |

Ein Admin des Kunden kann eine Meldung vom Hub jederzeit als behoben markieren; sie bleibt dann beim Kunden behoben. Eine
wartende Meldung kann er verwerfen; sie kommt nicht wieder. Jede Meldung vom Hub ist als *vom Dienstleister*
gekennzeichnet.

### Gruppen für den Dienstleister freigeben

Der Dienstleister kann alle beim Kunden ansprechen oder eine **Benachrichtigungsgruppe**, die der Kunde freigegeben hat:
*Computer → Gruppen*, Gruppe bearbeiten, **Für den Dienstleister freigeben**. Der Schalter erscheint nur, wenn ein
Hub verbunden ist. Unter *Einstellungen → Allgemein → Meldungen deines Dienstleisters* steht, welche Gruppen er sieht.

- Neue Gruppen sind **nicht** freigegeben; ihre Namen verlassen den Server nicht.
- Eine Meldung an eine Gruppe, die nicht freigegeben ist, wird niemandem angezeigt. Der Dienstleister sieht das bei der
  Meldung, erfährt aber nicht, ob es die Gruppe gibt. Geht die Meldung an mehrere Gruppen, bekommen sie die
  freigegebenen.
- Die Freigabe zu entziehen gilt für neue Meldungen. Eine laufende bleibt sichtbar, bis sie behoben ist. Wird eine Gruppe
  freigegeben, erscheint eine Meldung an sie, die beim Dienstleister noch aktiv ist.
- **Update von 0.9 oder älter:** War beim ersten Start von 0.10 ein Hub verbunden, bleiben alle vorhandenen Gruppen
  freigegeben, weil der Dienstleister sie bisher ansprechen konnte. Prüfe sie danach einmal. Ohne Hub ist keine
  freigegeben.

Wer in einer Gruppe ist, entscheidet der Kunde; der Hub kennt nur den Namen. Die Gruppe darf auch Entra-Gruppen enthalten: Der
Kunde legt sie einmal an, der Dienstleister spricht sie als `Kunde/Gruppe` an, ohne Zugriff auf den Tenant des Kunden.

Für seine eigenen Arbeitsplätze verbindet der Dienstleister den Hub wie jeden Server mit [Entra ID](entra-id.md), mit
seinem eigenen Tenant. Dann stehen auch im Hub Entra-Gruppen und -Benutzer für Meldungen, Regeln und Integrationen zur
Wahl.

## Was an den Hub geht

- Version und Name des Servers
- Computer, die in den letzten 30 Tagen den Client genutzt haben: Computername, Client-Version, letzter Kontakt
- Titel, Dringlichkeit und Art (von Hand, Monitoring …) **aller** aktiven Meldungen, auch der eigenen des Kunden
- Namen der **freigegebenen** Benachrichtigungsgruppen, nicht ihre Mitglieder
- die Einstellung für Meldungen des Dienstleisters und pro Meldung des Dienstleisters ihr Zustand beim Kunden mit
  dem Namen des lokalen Admins, der freigegeben, als behoben markiert oder verworfen hat
- mit Entra ID nur, wann der letzte Abgleich war und ob er veraltet ist – keine Gruppen, Mitglieder oder IDs
- bei einem stillen Alarm zusätzlich Kennung, Uhrzeit, ob ihn jemand sieht und wer sich darum kümmert (Benutzer und
  Computer); sein Titel enthält meist Benutzer- und Computernamen

Nicht gesendet: Benutzernamen außer den genannten, Namen nicht freigegebener Gruppen, Mitglieder von Gruppen,
Meldungstexte, Verzeichnisdaten, Einstellungen, Tokens.

Der Hub ersetzt die Gruppennamen mit jedem Bericht. In älteren Meldungen und in Sicherungen des Hubs können frühere
Namen weiter stehen. Ein Hub vor 0.10 zeigt abgelehnte Meldungen nur als *zugestellt*; die Freigabe gilt trotzdem.

## Lizenz

Kundenserver, die mit einem Hub verbunden sind, brauchen keine eigene Lizenz – unabhängig von der Zahl der PCs. Der
Hub braucht eine Hub-Lizenz (`LICENSE_KEY` im Hub); gezählt werden seine eigenen Computer und die aller Kunden, siehe
[Wie gezählt wird](lizenz.md#wie-gezählt-wird). Partnerkonditionen gibt es auf Anfrage über
[notiflag.de](https://notiflag.de). Siehe [Lizenz](lizenz.md).

## Protokoll

Für Entwickler eines eigenen Hubs ist das Protokoll offen dokumentiert:
[docs/HUB.md im Repository](https://github.com/GerryCrooked/notiflag/blob/main/docs/HUB.md#protocol) (Englisch).
