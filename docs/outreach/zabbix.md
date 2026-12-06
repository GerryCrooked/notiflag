# Zabbix

## Wege (Recherche 06.12.2026)

- **community-templates auf GitHub** (https://github.com/zabbix/community-templates): laut README nur
  *Templates*; Medientypen/Webhooks werden nicht erwähnt. → passt für `media_notiflag.yaml` vermutlich nicht
  **[PRÜFEN, ggf. per Issue dort nachfragen]**.
- **„Propose integration“** auf https://www.zabbix.com/integrations → https://www.zabbix.com/forms/integration_add.
  Laut Formular für *Softwarehersteller* mit Interesse an Technologiepartnerschaft (Einzelpersonen sollen
  GitHub nutzen). Notiflag ist ein Herstellerprodukt → **empfohlener Weg**.
  Pflichtangaben u. a.: Firma, Name, Funktion, geschäftliche E-Mail, Telefon, Land, Integrationstitel,
  Firmenbeschreibung, Logo (.svg/.png, ≤ 50 KB), Source, Created, Author, Compatibility, Zabbix-Versionen,
  Integrationsbeschreibung.
- Zusätzlich möglich: Beitrag im Zabbix-Forum **[PRÜFEN: passender Bereich, Regeln]**.

## Medientyp-Export – Prüfung

- `integrations/zabbix/media_notiflag.yaml`: `zabbix_export` Version 7.0, Typ WEBHOOK, Parameter
  `event_id, host, message, severity, trigger, update, url` (Zabbix-Makros), Skript enthalten.
- Laut README importiert und getestet mit Zabbix 7.0 (Problem und Recovery). Für 6.0–6.4 liegt das Skript
  einzeln bei (`notiflag-webhook.js`).
- **[PRÜFEN]** Import in Zabbix 7.2/7.4 testen, bevor „Zabbix versions“ mehr als 7.0 angibt.

## Formularfelder (Vorschlag)

- **Integration title:** Notiflag
- **Source:** https://github.com/GerryCrooked/notiflag/tree/main/integrations/zabbix
- **Author:** IT-Klein **[PRÜFEN]**
- **Compatibility / Zabbix versions:** 7.0 (media type import); 6.0–6.4 with the separate script **[PRÜFEN 7.2/7.4]**
- **Company description:** IT-Klein develops Notiflag, a self-hosted tool that shows outages and maintenance
  as a status bar on every Windows desktop in a company. **[PRÜFEN: Firmenbeschreibung ergänzen]**
- **Integration description:**

  > Notiflag turns Zabbix problems into a message every user sees: a slim coloured bar at the edge of each
  > Windows desktop, and a green all-clear when the trigger recovers or the problem is closed. Import the
  > Notiflag media type, enter the webhook URL of your self-hosted Notiflag server and add it to an action.
  > Rules in Notiflag turn technical trigger names into plain sentences; alerts without a rule wait for a
  > one-click approval, and a delay filters short blips. Messages can go to everyone, to computers by name
  > pattern or, with Active Directory, to groups and OUs. Free up to 10 PCs.
  > Guide: https://notiflag.de/en/integrations/zabbix/

- **Logo:** Notiflag-Logo als SVG oder PNG ≤ 50 KB **[PRÜFEN: Datei bereitstellen]**
