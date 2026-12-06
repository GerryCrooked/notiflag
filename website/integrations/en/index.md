---
id: integrations
title: Integrations
seo_title: Integrations: monitoring alerts on every Windows PC
description: Notiflag turns alerts from Zabbix, Checkmk, PRTG, Nagios, Grafana, RMM and ticketing tools into a bar on every Windows PC – with an all-clear.
lang: en
slug: integrations
order: 1
---

# Integrations

Your monitoring is the first to know the mail server is down. Your users are usually the last – and they call.
Notiflag closes that gap: an alert from your monitoring becomes a plain-language bar on every Windows desktop, and
the recovery becomes a green all-clear. No mailing list, no Teams channel nobody reads.

## How every integration works

1. In Notiflag you create an **integration** and get a webhook URL.
2. Your monitoring posts to that URL on **problem** and **recovery**.
3. A **rule** turns `mail01/SMTP CRITICAL` into "Email is down. We are on it." – or the alert waits for your
   approval with one click.
4. After an optional delay against short blips, the bar appears on the selected PCs. When the recovery arrives,
   it turns green and goes away.

## Detailed pages

| System | Connection | Tested |
|---|---|---|
| [Zabbix](/en/integrations/zabbix/) | Importable media type | Zabbix 7.0 |
| [Checkmk](/en/integrations/checkmk/) | Notification script | Checkmk 2.4 |
| [PRTG](/en/integrations/prtg/) | PowerShell script or HTTP action | Script with PowerShell 7, without PRTG |

## All supported systems

- **Monitoring:** Zabbix, Checkmk, PRTG, Nagios, Naemon, Icinga, Prometheus Alertmanager, Grafana, Uptime Kuma,
  LibreNMS, Azure Monitor
- **Microsoft 365:** Service Health *(in development)*, Power Automate for alert emails
- **RMM for IT service providers:** Datto RMM, N-able N-central, Tactical RMM, NinjaOne and Atera *(in development)*,
  ConnectWise, Kaseya VSA, N-sight via alert emails or a script
- **Ticketing:** Zammad, GLPI, Znuny/OTRS, Jira Service Management, ServiceNow, TOPdesk – so a known outage is shown
  to everyone instead of turning into twenty tickets
- **Anything else:** `curl`, scripts, backup jobs – through the [generic format](/en/docs/monitoring/#generic-format)

Which systems were tested with the real product and which only against vendor documentation is listed in
[Connect your monitoring](/en/docs/monitoring/#supported-systems).

## FAQ

### Do the PCs need anything besides the Notiflag client?

No. The client is a small Windows program without a service and without admin rights. Your monitoring only talks to
the Notiflag server, never to the PCs.

### Will users see every alert?

No. Alerts without a matching rule wait for your approval – or are ignored, depending on the setting. Rules and
recipients (everyone, computer patterns, AD groups, OUs) decide what users see.

### What does it cost?

Notiflag is free for up to 10 PCs, with every feature and no expiry. From 11 PCs you need a license; prices are on
the [home page](/en/#preise).

## Get started

Start the server with Docker in about 15 minutes: [Quick start](/en/docs/quickstart/).
