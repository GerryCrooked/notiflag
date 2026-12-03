---
id: zabbix
title: Zabbix
seo_title: Show Zabbix alerts on every Windows desktop | Notiflag
description: Show Zabbix problems to all users automatically – as a bar on every Windows PC, with an all-clear on recovery. Import the media type and you are done.
lang: en
slug: zabbix
order: 2
---

# Zabbix alerts on every Windows desktop

When a Zabbix trigger fires, you know. Your users don't. With Notiflag a Zabbix problem becomes a bar at the edge of
every Windows desktop: "Email is down. We are on it." When the problem recovers (or you close it by hand), the bar
turns green and goes away.

## What you get

- **Fewer calls during outages.** Users know before they reach for the phone.
- **Plain language instead of trigger names.** Rules turn `mail01/SMTP service is down` into a sentence everyone
  understands. Alerts without a rule wait for your approval.
- **Automatic all-clear.** The Zabbix recovery event resolves the message; nothing to follow up.
- **Targeted.** Everyone, computers by name pattern, or AD groups and OUs.
- **Self-hosted.** Zabbix only talks to your own Notiflag server; nothing goes to a cloud.

## Setup in three steps

1. **Create the integration in Notiflag.** *Settings → Monitoring → Add integration*, name `Zabbix`, *Hold for
   approval*, delay `60` seconds. Copy the webhook URL.
2. **Import the media type.** Zabbix 7.0 and later: *Alerts → Media types → Import* with `media_notiflag.yaml`.
   For Zabbix 6.0 to 6.4 the script is included on its own.
3. **User and action.** A user `notiflag` with read access to the relevant host groups gets the webhook URL as
   media. A trigger action sends problems **and recoveries** to that user – for example for every trigger tagged
   `audience: users`.

Full guide with every parameter and test:
[Zabbix guide on GitHub](https://github.com/GerryCrooked/notiflag/blob/main/integrations/zabbix/README.md).
Tested with Zabbix 7.0: trigger, action, media type, problem and recovery.

## How Zabbix maps to Notiflag

| Zabbix | Notiflag |
|---|---|
| Problem event | message opens |
| Recovery or closed manually | all-clear |
| Acknowledge, comment, severity change | skipped |
| *Not classified*, *Information* | Notice (blue) |
| *Warning*, *Average* | Degraded (yellow) |
| *High*, *Disaster* | Outage (red) |

Problem and recovery are matched by event ID (`zabbix-<event id>`), so the right recovery always resolves the right
message.

## Example rule

| Pattern | Title | Message |
|---|---|---|
| `mail*/*` | Email is down | Sending and receiving may not work right now. We are on it. |

More on rules, delay and recipients: [Connect your monitoring](/en/docs/monitoring/#rules).

## FAQ

### Which Zabbix versions are supported?

Zabbix 6.0 and later. From 7.0 you import the ready-made media type; for 6.0 to 6.4 you create it with the included
script.

### Do I need a Zabbix agent on the workstations?

No. Zabbix sends the alert by webhook to the Notiflag server, and the workstations pick it up there. Only the
Notiflag client runs on the PCs.

### What if a trigger flaps?

With a delay (for example 60 seconds) the message only appears if the problem lasts that long. If the recovery
arrives first, the message is dropped silently and nobody sees it.

### What does it cost?

Free for up to 10 PCs with every feature. From 11 PCs with a license – see [pricing](/en/#preise).

## Get started

[Start the server in 15 minutes](/en/docs/quickstart/) · [All integrations](/en/integrations/)
