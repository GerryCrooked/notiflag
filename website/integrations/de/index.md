---
id: integrations
title: Integrationen
seo_title: Integrationen: Monitoring-Alarme auf jedem Windows-PC
description: Notiflag zeigt Alarme aus Zabbix, Checkmk, PRTG, Nagios, Grafana, RMM- und Ticketsystemen als Leiste auf jedem Windows-PC – mit Entwarnung.
lang: de
slug: integrationen
order: 1
---

# Integrationen

Dein Monitoring weiß als Erstes, dass der Mailserver steht. Die Anwender erfahren es meist als Letzte – und rufen
an. Notiflag schließt diese Lücke: Ein Alarm aus dem Monitoring wird zu einer verständlichen Leiste auf jedem
Windows-Desktop, die Erholung zur grünen Entwarnung. Ohne E-Mail-Verteiler, ohne Teams-Kanal, den niemand liest.

## So funktioniert jede Anbindung

1. In Notiflag legst du eine **Integration** an und bekommst eine Webhook-URL.
2. Dein Monitoring schickt bei **Problem** und **Erholung** eine Nachricht an diese URL.
3. Eine **Regel** macht aus `mail01/SMTP CRITICAL` den Satz „E-Mail ist gestört. Wir arbeiten daran.“ –
   oder der Alarm wartet auf deine Freigabe per Klick.
4. Nach einer Wartezeit gegen kurze Aussetzer erscheint die Leiste auf den ausgewählten PCs. Kommt die Erholung,
   wird sie grün und verschwindet.

## Ausführliche Seiten

| System | Anbindung | Getestet |
|---|---|---|
| [Zabbix](/integrationen/zabbix/) | Medientyp zum Importieren | Zabbix 7.0 |
| [Checkmk](/integrationen/checkmk/) | Benachrichtigungsskript | Checkmk 2.4 |
| [PRTG](/integrationen/prtg/) | PowerShell-Skript oder HTTP-Aktion | Skript mit PowerShell 7, ohne PRTG |

## Alle unterstützten Systeme

- **Monitoring:** Zabbix, Checkmk, PRTG, Nagios, Naemon, Icinga, Prometheus Alertmanager, Grafana, Uptime Kuma,
  LibreNMS, Azure Monitor
- **Microsoft 365:** Service Health *(in Entwicklung)*, Power Automate für Alarm-Mails
- **RMM für IT-Dienstleister:** Datto RMM, N-able N-central, Tactical RMM, NinjaOne und Atera *(in Entwicklung)*,
  ConnectWise, Kaseya VSA, N-sight über Alarm-Mails oder Skript
- **Ticketsysteme:** Zammad, GLPI, Znuny/OTRS, Jira Service Management, ServiceNow, TOPdesk – damit eine
  bekannte Störung allen angezeigt wird und nicht zwanzig Tickets dazu entstehen
- **Alles andere:** `curl`, Skripte, Backup-Jobs – über das [allgemeine Format](/doku/monitoring/#allgemeines-format)

Welche Systeme mit dem echten Produkt getestet sind und welche nur nach Herstellerdoku, steht in
[Monitoring anbinden](/doku/monitoring/#unterstützte-systeme).

## Häufige Fragen

### Brauche ich auf den PCs etwas außer dem Notiflag-Client?

Nein. Der Client ist ein kleines Windows-Programm ohne Dienst und ohne Adminrechte. Das Monitoring spricht nur mit
dem Notiflag-Server, nie mit den PCs.

### Sehen die Anwender jeden Alarm?

Nein. Alarme ohne passende Regel warten auf deine Freigabe – oder werden je nach Einstellung ignoriert. Was die
Anwender sehen, entscheidest du mit Regeln und Empfängern (alle, Computer-Muster, AD-Gruppen, OUs).

### Was kostet das?

Bis 10 PCs ist Notiflag kostenlos, mit allen Funktionen und ohne Ablaufdatum. Ab 11 PCs brauchst du eine Lizenz,
die Preise stehen auf der [Startseite](/#preise).

## Loslegen

Den Server startest du in etwa 15 Minuten mit Docker: [Schnellstart](/doku/schnellstart/).
