# KI-Vorlage: Regeln für Monitoring-Meldungen

Mit dieser Vorlage lässt du einen KI-Assistenten eine Importdatei für Notiflag vorbereiten, zum Beispiel aus einer Liste eurer Server und Dienste oder aus typischen Alarmtexten.

## Inhalt

- `prompt.md`: Text für die KI. Unten deine Unterlagen einfügen. Er nennt schon die Empfängerarten, Benachrichtigungsgruppen und Quellen deines Notiflag-Servers zum Zeitpunkt des Herunterladens.
- `notiflag-monitoring-rules.v2.schema.json`: das genaue Dateiformat. Der KI mitgeben.
- `beispiel.json`: typische Regeln. Der KI mitgeben.

## Datenschutz

- Gib nur Server- und Dienstnamen, Gruppennamen und Objekt-IDs weiter. **Keine Benutzer- oder Mitgliederlisten**, keine E-Mail-Adressen, keine Telefonnummern.
- Nutze nur einen KI-Dienst, den deine Firma für solche Daten zugelassen hat.
- Diese Vorlage enthält aus deinem Notiflag nur die Namen der Benachrichtigungsgruppen und Quellen und welche Empfängerarten eingeschaltet sind.

## Danach

1. Die Datei der KI speichern und in Notiflag unter Regeln → Monitoring mit „Importieren…“ öffnen.
2. Notiflag prüft jede Regel und zeigt eine Vorschau. Gespeichert wird erst mit „Übernehmen“.
3. Meldet die Vorschau Probleme, gib sie der KI zurück und lass die Datei korrigieren.
4. Lies die Reihenfolge noch einmal selbst: Es gilt die erste passende Regel von oben. Notiflag markiert Regeln, die nie greifen können.
5. Unter „Frühere Stände…“ kannst du den Stand vor dem Import zurückholen.
