# Outreach – Entwürfe

Entwürfe für Einträge und Beiträge außerhalb von notiflag.de. **Nichts davon ist eingereicht oder gepostet.**
Fakten stammen aus diesem Repo und der Doku; was nicht belegt ist, steht als **[PRÜFEN]** im Text.
Stand der Recherche: 06.12.2026.

| Plattform | Einreichungslink | Was du tun musst | Status |
|---|---|---|---|
| Checkmk Exchange | https://exchange.checkmk.com/how-to-upload | Konto anlegen, MKP auf Testsite bauen und testen, Lizenzfrage klären, hochladen | Entwurf |
| Zabbix | https://www.zabbix.com/forms/integration_add (Hersteller) | Weg wählen (Hersteller-Formular oder Forum), Logo ≤ 50 KB, Formular ausfüllen | Entwurf |
| PRTG Sensor Hub | https://www.paessler.com/sensor-hub („Submit your script“) | Skript einmal in echtem PRTG testen, Formular ausfüllen | Entwurf, Test offen |
| alternativeTo | https://alternativeto.net (Konto → „Add app“) **[PRÜFEN]** | Alternativen prüfen, Eintrag anlegen | Entwurf |
| administrator.de | https://administrator.de | Regeln zu Eigenwerbung lesen, Beitrag posten | Entwurf |
| Reddit r/sysadmin | https://www.reddit.com/r/sysadmin/ | Regeln zu Vendor-/Eigenwerbung lesen, Beitrag posten | Entwurf |
| it-klein.com | – | Textbaustein auf Produkt-/Referenzseite einsetzen | Entwurf |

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
