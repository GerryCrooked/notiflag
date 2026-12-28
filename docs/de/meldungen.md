---
id: messages
title: Meldungen
seo_title: Meldungen senden: Störung, Hinweis, Behoben – Doku
description: Meldungen schreiben, zeitlich planen, freigeben und beenden – und wann Störung, Einschränkung oder Hinweis die richtige Dringlichkeit ist.
lang: de
slug: meldungen
order: 6
---

# Meldungen

Eine Meldung ist das, was auf der Leiste steht: ein Titel, optional ein Text, eine Dringlichkeit und die
Empfänger. Sie kommt von einem Admin, aus dem Monitoring, vom Hub des Dienstleisters oder als stiller Alarm.

## Die Seite „Meldungen“

Oben steht in Worten, was gerade ist, zum Beispiel „Alles ruhig“ oder „Eine Störung läuft“. Darunter steht der letzte
Eingang je Quelle.

| Bereich | Inhalt |
|---|---|
| **Stiller Alarm** | Offene [stille Alarme](stiller-alarm.md) stehen ganz oben |
| **Was ist los?** | Hier meldest du von Hand: Ein Klick oder der erste Buchstabe klappt das Formular auf |
| **So sieht es gerade aus** | Die Leiste, wie sie die PCs zeigen. Mehrere Meldungen wechseln sich ab, stille Alarme stehen nur in der Liste. Sobald du schreibst, siehst du dort deine Meldung |
| **Läuft gerade** | Was gerade angezeigt wird, so wie auf der Leiste |
| **Braucht dich** | Meldungen aus Monitoring oder vom Dienstleister, die auf eine Freigabe warten und die noch niemand sieht |
| **Geplant** | Was erst zu einem späteren Zeitpunkt erscheint |
| **Zuletzt beendet** | Die letzten 15 behobenen, abgesagten oder verworfenen Meldungen |

Auf einem neuen Server führt die Seite in drei Schritten zur ersten Meldung aus dem Monitoring: Computer anbinden, Quelle
verbinden, Regel anlegen. Ist alles erledigt, verschwindet der Kasten.

Jede Zeile zeigt, wer die Meldung angelegt, freigegeben und beendet hat und an wen sie geht. Ab 0.14 steht dort auch, an
wie vielen Arbeitsplätzen sie **angekommen** ist: Der Server hat sie dorthin ausgeliefert. Ob jemand sie gelesen hat,
weiß Notiflag nicht. Bei stillen Alarmen und bei Meldungen aus älteren Versionen fehlt die Zahl.

## Eine Meldung schreiben

**Meldungen → Von Hand melden**:

| Feld | Hinweise |
|---|---|
| **Titel** | Höchstens 120 Zeichen. Steht groß auf der Leiste – kurz und für Anwender verständlich: „E-Mail ist gestört“ |
| **Nachricht** | Optional, höchstens 1500 Zeichen. Was Anwender wissen oder tun sollen: „Wir arbeiten daran. Bitte keine Tickets dazu.“ |
| **Dringlichkeit** | Störung, Einschränkung oder Hinweis (siehe unten) |
| **Wer soll es sehen?** | **Alle**, ein [Favorit](empfaenger.md#favoriten) oder eine Benachrichtigungsgruppe als Kachel oder über die Suche: weitere Benachrichtigungsgruppen, Computer und Muster wie `PC-LAGER-*`, mit Active Directory oder Entra ID auch Gruppen, OUs und Benutzer. Siehe [Empfänger](empfaenger.md) |
| **Zeitplan** (optional) | *Anzeigen ab* und *Automatisch beenden um* |

Daneben siehst du, wie die Meldung auf der Leiste aussehen wird.

**Senden** – die Meldung ist in etwa einer Sekunde auf den Bildschirmen. Es ist niemand vorausgewählt: Solange Titel oder
Empfänger fehlen, ist der Knopf gesperrt und sagt, was fehlt. Bei **Alle** fragt Notiflag nach. Liegt *Anzeigen ab* in
der Zukunft, heißt der Knopf **Einplanen**. Sagst du eine geplante
Meldung ab, bevor sie beginnt, erscheint sie auf keinem Bildschirm, auch nicht als „Behoben“.

Ab 0.14 steht am Knopf, wie viele das gerade erreicht: „An 38 Arbeitsplätze senden“ (siehe
[Wie viele Arbeitsplätze?](empfaenger.md#wie-viele-arbeitsplätze)).

Schreib nichts Vertrauliches in Meldungen: Welche Meldung ein Computer anzeigt, bestimmt die Auswahl der
Empfänger – lesen könnte sie jeder mit dem Client-Token (siehe [Sicherheit und
Datenschutz](sicherheit-und-datenschutz.md)).

## Dringlichkeiten

| Dringlichkeit | Farbe | Wofür |
|---|---|---|
| **Störung** | Rot | Etwas geht nicht: E-Mail, ERP, Internet |
| **Einschränkung** | Orange | Geht, aber langsam oder teilweise |
| **Hinweis** | Blau | Geplante Wartung, Information |
| **Behoben** | Grün | Wird automatisch angezeigt, wenn eine Meldung behoben ist |
| **Stiller Alarm** | Violett | Nur für [stille Alarme](stiller-alarm.md) |

Die Bezeichnungen vor dem Titel („Störung“, „Hinweis“ …) kannst du unter *Einstellungen → Leiste und Töne →
Selten gebraucht → Bezeichnungen vor dem Titel* ändern.

## Planen

- **Anzeigen ab**: Die Meldung erscheint erst zu diesem Zeitpunkt. Bis dahin steht sie unter *Geplant* mit
  „Anzeigen ab …“; **Absagen** nimmt sie zurück.
- **Automatisch beenden um**: Zu diesem Zeitpunkt wird sie beendet, als hätte jemand *Als behoben markieren* geklickt.

Beispiel Wartungsfenster: Titel „ERP heute 20–21 Uhr nicht verfügbar“, Hinweis, *Anzeigen ab* 08:00,
*Automatisch beenden um* 21:00.

## Eine laufende Meldung ändern

Ab 0.14 änderst du mit **Ändern** Titel, Nachricht, Dringlichkeit und Ende einer laufenden oder geplanten Meldung, bei
einer geplanten auch den Beginn. Der neue Text erscheint sofort auf den Bildschirmen, ohne „Behoben“ und ohne neuen Ton.
An der Meldung steht, wer sie zuletzt wann geändert hat.

- **Empfänger** lassen sich nicht ändern. Beende die Meldung und sende eine neue.
- Eine Meldung aus dem **Monitoring** endet weiter mit dessen Entwarnung. Wiederholte Alarme überschreiben deinen Text
  nicht.
- **Stille Alarme** und Meldungen vom **Dienstleister** lassen sich nicht ändern. Auf einem Hub gilt das auch für
  Meldungen, die schon an Kunden gingen.
- Hat inzwischen ein anderer Admin dieselbe Meldung geändert, siehst du beim Speichern den aktuellen Stand. Du
  übernimmst ihn oder ersetzt ihn mit deinen Eingaben.

Hattest du gerade eine andere Meldung angefangen, ist sie danach wieder im Formular.

## Vorlagen

Ab 0.14 stehen über dem Titel **Vorlagen** für Meldungen, die immer wieder vorkommen. Ein Klick füllt Titel, Nachricht,
Dringlichkeit und Empfänger aus. Gesendet wird erst, wenn du auf **Senden** klickst. Hast du schon etwas getippt, fragt
Notiflag vor dem Ersetzen.

Unter **Vorlagen verwalten** legst du sie an, änderst, sortierst und löschst sie:

- Höchstens 50, gleich für alle Admins. Die ersten 8 sind Knöpfe, die übrigen stehen in einer Liste daneben.
- Eine Vorlage **ohne Empfänger** heißt „beim Senden wählen“, nicht „alle“.
- Neue Server starten mit fünf Beispielen: E-Mail, Internet, Telefon, Drucker und Wartung. Auf bestehenden Servern holst
  du sie mit **Beispiele hinzufügen**.

## Erneut verwenden

**Erneut verwenden** an einer beendeten Meldung (ab 0.14) füllt das Formular mit ihrem Text, ihrer Dringlichkeit und
ihren Empfängern, ohne Zeitplan. Gibt es einen Empfänger nicht mehr, fehlt er, und das Formular nennt ihn. Ist keiner
mehr übrig, wählst du neu. Das gilt auch für Vorlagen.

## Freigeben und verwerfen

Meldungen aus dem Monitoring ohne passende Regel – je nach Einstellung der Quelle – und Meldungen vom
Dienstleister – je nach *Meldungen deines Dienstleisters* – landen unter **Braucht dich**. Dort sieht sie
noch niemand.

- **Veröffentlichen**: Die Meldung erscheint sofort.
- **Anpassen…** (ab 0.14, nur Alarme aus dem Monitoring): Öffnet den Alarm im Formular, siehe unten.
- **Regel daraus machen**: Legt eine [Regel](monitoring.md) an, damit derselbe Alarm nächstes Mal nicht wartet.
- **Verwerfen** (mit Rückfrage): Eine Meldung aus dem Monitoring wird gelöscht; meldet das Monitoring dasselbe Problem später
  erneut, entsteht eine neue. Eine Meldung vom Dienstleister bleibt als *verworfen* in der Historie und kommt
  nicht wieder, auch wenn der Dienstleister sie aktiv hält.

Kommt die Erholung aus dem Monitoring, bevor jemand freigegeben hat, verschwindet die Meldung von selbst.

### Vor der Freigabe anpassen

Ab 0.14. Mit **Anpassen…** änderst du Titel, Nachricht, Dringlichkeit und Empfänger, auch mit einer Textvorlage. Dann:

- **Senden und Regel anlegen**: Sendet die Meldung und legt eine Regel für die Quelle des Alarms an. Unter **Die neue Regel
  gilt für** wählst du den Umfang, das Muster steht daneben. Die Regel übernimmt Dringlichkeit und Empfänger und die Texte,
  die du geändert hast; unveränderte kommen aus dem jeweiligen Alarm. Meldung und Regel gelingen zusammen oder gar nicht.
- **Nur dieses Mal senden**: Legt keine Regel an. Der nächste Alarm dieser Art wartet wieder.

Gibt es schon eine Regel, die den Alarm abdeckt, steht sie dort, und es wird keine zweite angelegt. Ist der Alarm inzwischen
vorbei, verworfen oder von jemand anderem freigegeben, sagt das Formular das: Es wird nichts gesendet und keine Regel
angelegt. Meldungen vom Dienstleister lassen sich nur veröffentlichen oder verwerfen.

## Als behoben markieren

**Als behoben markieren** an einer laufenden Meldung: Die Leiste wird grün mit dem Titel der Meldung und verschwindet nach der
eingestellten Zeit (*„Behoben“ anzeigen für*, Standard 90 Sekunden). Meldungen aus dem Monitoring beendet das
Monitoring selbst, sobald das Problem behoben ist; du kannst sie trotzdem jederzeit von Hand als behoben markieren. Einen stillen
Alarm beendest du mit *Entwarnen*.

## Wer hat was getan?

Jede Meldung hält fest, wer sie angelegt hat, und – falls zutreffend – wer sie freigegeben und beendet hat:

| Angezeigt als | Herkunft |
|---|---|
| Benutzername oder `admin` | Ein Admin in der Weboberfläche |
| *Monitoring* + Name der Quelle | Ein Monitoring-System |
| *API* | Ein Skript mit dem `ADMIN_TOKEN` |
| *Dienstleister* | Der Hub des Dienstleisters |
| *stiller Alarm* | Ein Anwender per Tastenkombination |
| *Zeitplan* | Automatisch zum geplanten Ende |

Beendete Meldungen bleiben `RETENTION_DAYS` Tage (Standard 90) in der Datenbank.

## Meldungen per Skript

```bash
curl -X POST https://status.example.com/api/admin/incidents \
  -H "Authorization: Bearer $ADMIN_TOKEN" -H 'Content-Type: application/json' \
  -d '{"title":"Wartung heute Abend","message":"ERP 20-21 Uhr offline","severity":"info","targets":["host:PC-BUCH-*"]}'
```

Für Monitoring-Systeme gibt es eigene Webhooks, die Meldungen auch wieder beenden – siehe [Monitoring anbinden](monitoring.md). Alle
Felder: [API](api.md).
