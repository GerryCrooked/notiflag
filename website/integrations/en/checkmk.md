---
id: checkmk
title: Checkmk
seo_title: Show Checkmk alerts on every Windows desktop | Notiflag
description: Show Checkmk alerts (CRIT, DOWN) to all users automatically – as a bar on every Windows PC, with an all-clear on OK. One notification script, one rule.
lang: en
slug: checkmk
order: 3
---

# Checkmk alerts on every Windows desktop

When a Checkmk service goes CRIT or a host goes DOWN, Notiflag tells your users too – as a slim bar at the edge of
every Windows desktop, in words they understand: "The intranet is unreachable. We are on it." When everything is OK
again, the bar turns green and goes away.

## What you get

- **Fewer calls during outages.** Users know before they reach for the phone.
- **Plain language instead of plugin output.** Rules turn `intranet01/HTTPS CRIT` into a sentence everyone
  understands. Alerts without a rule wait for your approval.
- **Automatic all-clear.** The Checkmk recovery resolves the message.
- **Targeted.** Everyone, computers by name pattern, or AD groups and OUs.
- **Every edition.** Checkmk 2.0 and later, Raw, Enterprise and Cloud – the script is plain Python 3 without extra
  modules.

## Setup in three steps

1. **Create the integration in Notiflag.** *Settings → Monitoring → Add integration*, name `Checkmk`, *Hold for
   approval*, delay `60` seconds. Copy the webhook URL.
2. **Install the script.** As the site user, copy it to `~/local/share/check_mk/notifications/notiflag` and make it
   executable. No restart needed.
3. **Notification rule.** *Setup → Events → Notifications → Add notification rule*: host *Up ↔ Down*, service
   *Any → Critical* and *Any → OK*, filtered to what affects users (for example host label `audience:users`).
   Method **Notiflag**, parameter 1 is the webhook URL.

Full guide with command-line tests:
[Checkmk guide on GitHub](https://github.com/GerryCrooked/notiflag/blob/main/integrations/checkmk/README.md).
Tested with Checkmk 2.4 Raw: host and service problems, recoveries, skipped acknowledgements.

## How Checkmk maps to Notiflag

| Checkmk | Notiflag |
|---|---|
| `PROBLEM` | message opens |
| `RECOVERY` | all-clear |
| Acknowledgement, downtime, flapping | skipped |
| Service `WARNING` | Degraded (yellow) |
| Service `CRITICAL`, `UNKNOWN`, host `DOWN`, `UNREACHABLE` | Outage (red) |

The key is `host/service`. A change from WARN to CRIT does not create a second message.

## FAQ

### Does it work with Checkmk Raw Edition?

Yes. The script uses the standard notification interface available in every edition from 2.0.

### What about distributed setups?

Place the script on every site that sends notifications.

### Will users see warnings too?

Only if you add *Any → Warning* to the rule. Many show users only CRIT and DOWN.

### What does it cost?

Free for up to 10 PCs with every feature. From 11 PCs with a license – see [pricing](/en/#preise).

## Get started

[Start the server in 15 minutes](/en/docs/quickstart/) · [All integrations](/en/integrations/)
