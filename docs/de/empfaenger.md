---
id: recipients
title: Empfänger
seo_title: Empfänger und Gruppen festlegen – Notiflag Doku
description: Meldungen an alle schicken oder gezielt an Computer nach Namensmuster, an AD-Gruppen, OUs, einzelne Benutzer oder Benachrichtigungsgruppen.
lang: de
slug: empfaenger
order: 7
---

# Empfänger

Ohne Empfänger geht eine Meldung an **alle**. Sonst sieht sie jeder Computer und jeder Benutzer, auf den
mindestens einer der gewählten Empfänger passt.

## Arten von Empfängern

| Art | Beispiel | Passt auf | Braucht |
|---|---|---|---|
| **Computer** | `PC-EMPFANG-01` | genau diesen Computer; Auswahl aus den Computern, die sich in den letzten 30 Tagen gemeldet haben | – |
| **Computer-Muster** | `PC-BUCH-*`, `TS0?` | Computernamen; `*` = beliebig viele Zeichen, `?` = genau eins, Groß-/Kleinschreibung egal | – |
| **Benachrichtigungsgruppe** | *Buchhaltung* | alles, was die Gruppe enthält | – |
| **Gruppe** | `CN=Buchhaltung,OU=Gruppen,DC=example,DC=local` | Mitglieder der AD-Gruppe, auch über verschachtelte Gruppen | Active Directory |
| **OU** | `OU=Standort Ulm,DC=example,DC=local` | Benutzer in dieser OU und darunter | Active Directory |
| **Benutzer** | `anna` | genau dieser Anmeldename (`sAMAccountName`) | Active Directory |
| **Entra-Gruppe** | *Vertrieb* | Mitglieder der Entra-Gruppe, auch über verschachtelte Gruppen | Entra ID |
| **Entra-Benutzer** | *Anna Beispiel* | genau dieses Entra-Konto | Entra ID |

Im Formular wählst du die Art und tippst den Anfang des Namens; Notiflag schlägt passende Computer, Gruppen, OUs,
Benutzer und Benachrichtigungsgruppen vor. Bei Entra tippst du mindestens zwei Zeichen des Namens und hakst die
Treffer an; gespeichert wird die Objekt-ID, Umbenennen in Entra schadet also nicht. Höchstens 50 Empfänger pro Meldung.

**Gut zu wissen:**

- Computer-Muster vergleichen den **Computernamen**, den der Client meldet – auf einem Terminalserver ist das der
  Name des Terminalservers.
- Verschachtelte Gruppen zählen mit, bei AD seit Version 0.9.0.
- Entra-Empfänger treffen nur Computer mit **geprüftem** Entra-Konto: Client ab 0.9.0 auf einem in Entra eingebundenen
  PC (siehe [Entra ID](entra-id.md)). Entra-Gerätegruppen gehen [nicht](entra-id.md#keine-gerätegruppen).
- Benutzer, Gruppen und OUs funktionieren nur, wenn der angemeldete Windows-Benutzer im Verzeichnis gefunden wird
  (siehe [Active Directory](active-directory.md)).

## Benachrichtigungsgruppen

Eine Benachrichtigungsgruppe fasst beliebige Empfänger unter einem Namen zusammen – zum Beispiel *Buchhaltung* =
OU Buchhaltung + Computer `PC-BUCH-*` + Benutzer `chefin`.

**Computer → Gruppen → Neue Gruppe**: Name, Mitglieder (dieselben Arten wie oben), **Anlegen**. Danach steht die Gruppe bei jeder Meldung, Regel und Quelle als Empfänger zur Wahl.

Warum Gruppen?

- Wer dazugehört, pflegst du an einer Stelle; Regeln und Quellen bleiben unverändert.
- Ein neuer Name wirkt überall sofort: in Einstellungen, Regeln, Quellen und allen Meldungen, die noch laufen,
  geplant sind oder auf Freigabe warten. Beendete Meldungen im Verlauf behalten den alten Namen.
- Mit einem [Hub](dienstleister-hub.md) sieht dein Dienstleister nur die **Namen** der Gruppen, die du für ihn
  [freigibst](dienstleister-hub.md#gruppen-für-den-dienstleister-freigeben), und kann sie ansprechen – wer drin ist,
  entscheidest du.
- Der [stille Alarm](stiller-alarm.md) geht typischerweise an eine Gruppe wie *Empfang und Haustechnik*.

Neben den Mitgliedern steht, **wo die Gruppe benutzt wird**, mit dem Weg zu jeder Regel, Quelle, Einstellung, Vorlage und
offenen Meldung. Löschen lässt sich eine Gruppe erst, wenn sie nirgends mehr verwendet wird: nicht in den Einstellungen, in keiner
Regel, keiner Quelle, keiner [Vorlage](meldungen.md#vorlagen) und keiner offenen Meldung. Sonst nennt die Fehlermeldung die Stelle. Steht bei einer
Quelle aus einer älteren Version noch eine Gruppe, die es nicht mehr gibt, zeigt die Karte der Quelle
eine Warnung; wähle dann die Empfänger neu.

## Wie viele Arbeitsplätze?

Ab 0.14 zeigt Notiflag, wie viele Arbeitsplätze ein Empfänger gerade erreicht: auf den Kacheln, in der Suche, am Knopf
zum Senden und bei jeder Gruppe.

- Ein **Arbeitsplatz** ist ein Benutzer an einem verbundenen Computer. Ein PC zählt einmal, ein Terminalserver einmal je
  angemeldetem Benutzer. Wer in mehreren Gruppen ist, zählt trotzdem nur einmal.
- **Verbunden** heißt: in den letzten 90 Sekunden gemeldet und nicht abgemeldet. Wer später dazukommt, sieht eine
  laufende Meldung trotzdem.
- **Zahl unbekannt** steht bei Entra-Gruppen, die noch nirgends verwendet werden: Notiflag liest nur die Mitglieder
  verwendeter Gruppen. Senden geht trotzdem. Mit einem Stern oder der ersten Meldung wird die Gruppe gelesen.
- **Nicht bekannt** oder **passt zurzeit auf keinen Computer** steht in der Suche bei einem Namen oder Muster, zu dem
  sich in den letzten 30 Tagen kein Computer gemeldet hat. Oft ist das ein Tippfehler.

## Favoriten

Der **Stern** (ab 0.14) legt einen Empfänger als Kachel über die Suche in *Von Hand melden*. Du findest ihn in der Suche
dort und unter **Computer → Gruppen**.

- Einen Stern bekommen Benachrichtigungsgruppen, AD-Gruppen, OUs und Entra-Gruppen, höchstens 8 zusammen. **Alle** hat
  immer eine eigene Kachel und zählt nicht mit.
- Die Sterne liegen auf dem Server und gelten für alle Admins.
- Die Reihenfolge änderst du unter **Computer → Gruppen**: Gruppe wählen, dann **Weiter nach vorn** oder **Weiter nach
  hinten**.
- Ohne Sterne stehen dort die ersten 8 Benachrichtigungsgruppen.
- Gibt es eine AD- oder Entra-Gruppe nicht mehr, ist ihre Kachel als „nicht gefunden“ markiert und nicht wählbar. Löschst
  du eine Benachrichtigungsgruppe, verschwindet ihr Stern mit.

## Wo Empfänger gesetzt werden

| Ort | Wirkung |
|---|---|
| Von Hand melden | Empfänger dieser Meldung |
| Regel (Monitoring) | Empfänger aller Meldungen, auf die die Regel passt |
| Quelle → *Empfänger* | Empfänger von Meldungen dieser Quelle ohne passende Regel |
| Stiller Alarm | Wer den Alarm sieht |
| Hub des Dienstleisters | Alle bei dir oder eine Benachrichtigungsgruppe, die du freigegeben hast |

Empfänger entscheiden, **wer eine Meldung angezeigt bekommt** – nicht, wer sie lesen könnte. Vertrauliches gehört
nicht in Meldungen (siehe [Sicherheit und Datenschutz](sicherheit-und-datenschutz.md)).
