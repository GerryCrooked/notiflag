# Outreach – Entwürfe

Entwürfe für Einträge und Beiträge außerhalb von notiflag.de. **Nichts davon ist eingereicht oder gepostet.**
Fakten stammen aus diesem Repo und der Doku; was nicht belegt ist, steht als **[PRÜFEN]** im Text.
Stand der Recherche: 06.12.2026 (Regeln der Plattformen am 06.12. nachgelesen, Quellen in den Dateien).

| Plattform | Einreichungslink | Was du tun musst | Status |
|---|---|---|---|
| Checkmk Exchange | https://exchange.checkmk.com/how-to-upload | Lizenz entscheiden (GPL v2 fürs Skript), MKP auf Testsite bauen und testen, hochladen | Entscheidung offen |
| Zabbix | https://www.zabbix.com/forms/integration_add (Hersteller) | Logo ≤ 50 KB bereitstellen, Formular ausfüllen | bereit |
| PRTG Sensor Hub | https://www.paessler.com/sensor-hub („Submit your script“) | Skript einmal in echtem PRTG testen, Formular ausfüllen | Entwurf, Test offen |
| alternativeTo | https://alternativeto.net/signup → E-Mail bestätigen → „Suggest new application“ | Alternativen prüfen, Eintrag anlegen | bereit |
| administrator.de | https://administrator.de | **Nicht posten:** kommerzielle Eigenwerbung verboten; nur Profil-Homepage oder bezahlter Showcase | zurückgestellt |
| Reddit r/sysadmin | https://www.reddit.com/r/sysadmin/ | Regeln selbst lesen (für mich nicht abrufbar), erst dann posten | Regeln offen |
| it-klein.com | – | Textbaustein auf Produkt-/Referenzseite einsetzen | bereit |

Dateien: [checkmk-exchange.md](checkmk-exchange.md) · [zabbix.md](zabbix.md) · [prtg.md](prtg.md) ·
[alternativeto.md](alternativeto.md) · [community-posts.md](community-posts.md) · [it-klein.md](it-klein.md)

## Gemeinsame Fakten (aus Repo/Doku)

- Statusleiste am Rand jedes Windows-Desktops (Windows 10/11, Terminalserver) für Störung, Einschränkung,
  Hinweis; grüne Entwarnung, wenn behoben.
- Server selbst gehostet (Docker, eine Binärdatei mit SQLite), Client eine native Windows-EXE; keine Cloud.
- Neue Meldung ist in etwa einer Sekunde auf dem Bildschirm (Long-Poll).
- Problem öffnet eine Meldung, Recovery beendet sie; Regeln übersetzen Monitoring-Texte in verständliche Sätze,
  alles ohne Regel wartet auf Freigabe; Wartezeit filtert kurze Ausreißer.
- Bis 10 PCs kostenlos mit allen Funktionen, darüber Lizenzschlüssel. Nichts wird gesperrt.
- Server-Code: AGPL-3.0 (Datei `LICENSE`).
- Anbieter laut Impressum: IT Beratung, -Service & Webdesign – Gerhard Klein (Marke „IT-Klein“).

## Empfohlene Reihenfolge

1. **alternativeTo** – kein Test nötig, Eintrag mit Link auf notiflag.de und GitHub.
2. **Zabbix** – Medientyp ist mit 7.0 getestet; Herstellerformular.
3. **PRTG Sensor Hub** – erst nach einem Test in einer echten PRTG-Installation.
4. **Checkmk Exchange** – erst nach der Lizenzentscheidung und einem MKP-Test; Risiko „fremde API“ (siehe Datei).
5. **Reddit** – nur, wenn die aktuellen Regeln Eigenwerbung in dieser Form erlauben.
