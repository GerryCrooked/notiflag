---
id: prtg
title: PRTG
seo_title: Show PRTG notifications on every Windows desktop | Notiflag
description: Show PRTG sensors going Down or Warning to all users – as a bar on every Windows PC, with an all-clear on Up. Via PowerShell script or HTTP action.
lang: en
slug: prtg
order: 4
---

# PRTG alerts on every Windows desktop

When the PRTG sensor for mail, ERP or VPN goes *Down*, Notiflag shows it to every user – as a bar at the edge of
every Windows desktop: "The ERP system is unavailable. Please save your work." When the sensor is *Up* again, the
bar turns green and goes away.

## What you get

- **Fewer calls during outages.** Users know before they reach for the phone.
- **Plain language instead of sensor messages.** Rules turn `SMTP (mail01.example.local)` into a sentence everyone
  understands. Alerts without a rule wait for your approval.
- **Automatic all-clear.** PRTG's "condition clears" notification resolves the message.
- **Targeted.** Everyone, computers by name pattern, or AD groups and OUs.
- **Fits Windows shops.** PRTG and the Notiflag client both run on Windows; the client ships as an MSI for GPO or
  Intune.

## Setup in three steps

1. **Create the integration in Notiflag.** *Settings → Monitoring → Add integration*, name `PRTG`, *Hold for
   approval*, delay `60` seconds. Copy the webhook URL.
2. **Script on the PRTG core server.** Copy `notiflag.ps1` to
   `C:\Program Files (x86)\PRTG Network Monitor\Notifications\EXE\` and store the webhook URL in a file only
   administrators and the PRTG service can read.
3. **Notification template and triggers.** Template `Notiflag` with *Execute Program* (`notiflag.ps1`). On the
   sensors users notice (mail, intranet, ERP, VPN), a state trigger: *Down* for 60 seconds → Notiflag, **and when
   the condition clears → Notiflag**.

Can't place a script on the PRTG server? The built-in *Execute HTTP Action* works too, with fewer options – see the
guide.

Full guide:
[PRTG guide on GitHub](https://github.com/GerryCrooked/notiflag/blob/main/integrations/prtg/README.md).
The script was tested with PowerShell 7 against a Notiflag server – every PRTG state, umlauts and quotes in sensor
messages. PRTG itself was not part of the automated test.

## How PRTG maps to Notiflag

| PRTG status | Notiflag |
|---|---|
| Down, Down (Partial) | Outage (red) |
| Warning, Unusual | Degraded (yellow) |
| Up | all-clear |
| Down (Acknowledged), Paused, Unknown | skipped |

The key is the sensor ID (`prtg-<id>`). If a sensor goes from *Down* to *Warning*, the first message stays until it
is *Up* again.

## FAQ

### Do I need to allow PowerShell scripts on the PRTG server?

If scripts are blocked there, yes: once, `Set-ExecutionPolicy RemoteSigned`. The guide explains why this may be
needed in both the 64-bit and the 32-bit PowerShell.

### Where should I put the triggers?

On the few sensors users actually notice, or on a group with exactly those devices. Triggers are inherited; one on
the root group creates too much noise.

### Does it work with PRTG Hosted Monitor?

You usually cannot place your own scripts there. Use the *HTTP action*; the Notiflag server must then be reachable from the
internet.

### What does it cost?

Free for up to 10 PCs with every feature. From 11 PCs with a license – see [pricing](/en/#preise).

## Get started

[Start the server in 15 minutes](/en/docs/quickstart/) · [All integrations](/en/integrations/)
