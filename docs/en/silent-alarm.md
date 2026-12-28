---
id: silent-alarm
title: Silent alarm
seo_title: Silent alarm: call for help quietly with a hotkey
description: Call for help quietly with a key combination, for example at reception, in medical practices or law offices – set up, test, limits and privacy.
lang: en
slug: silent-alarm
order: 9
---

# Silent alarm

A user presses a key combination on their computer, for example `Ctrl+Alt+Shift+H` (the same as `AltGr+Shift+H`). The chosen recipients immediately see
a violet message such as "Silent alarm from anna at PC-RECEPTION-01". **Nothing** appears on the computer where it was
pressed – no confirmation, no sound, not even in its own bar.

Meant for reception desks, counters, practices, law firms and anyone who may need help without drawing attention.

> **Not an emergency call system.** The silent alarm depends on the network, the server and someone looking at a
> screen. There is no acknowledgement towards the person who pressed the keys. Keep your regular emergency
> procedures and agree what an alarm means and who goes to check.

## Switch it on

**Settings → Silent alarm**:

| Setting | Default | Notes |
|---|---|---|
| *Allow the silent alarm on all computers* | off | Enables the key combination on all clients; off = it is removed again within seconds |
| *Key combination* | `Ctrl+Alt+Shift+H` | Ctrl, Alt, Shift or Win plus a function key, or two or three of them plus a character. `AltGr` is read as `Ctrl+Alt`. Ctrl+Alt plus a character alone is refused (that is AltGr and types `@`, `€` …). Up to 0.6 the default was `Ctrl+Shift+F12`; saved settings keep their combination |
| *Press twice* | off | The combination has to be pressed twice within 3 seconds, against accidental alarms. Clients before 0.7 still raise on the first press |
| *Ignore repeats for (s)* | 300 | Counted from when the alarm was raised: further alarms from the same session are ignored this long. Under *Rarely needed* |
| *End after (min, 0 = when resolved)* | 0 | 0 = the alarm stays until someone resolves it. Under *Rarely needed* |

## Who gets the alarm

**Rules → Silent alarm → For everyone else** (last row of the list): recipients, fallback, steps and text for every alarm
that no [rule](#rules-other-recipients-depending-on-who-raises-it) fits. The default is *Everyone*; best choose a
[notification group](recipients.md#notification-groups) such as *Reception and facilities*.

*Title* and *Message* are under **Text of the message**. `{user}` and `{computer}` are replaced. Left empty, the standard
text of the server language applies, in English "Silent alarm from {user} at {computer}" and "Please check on them now."

**How this alarm runs** says in words what happens with the chosen values: who gets it at once, who is added when, and when
it goes to everyone.

### If none of the recipients is online

*If none of the recipients is online* decides what happens when, at the time of the alarm or later while it is
open, no computer among the recipients is reachable (its client has not contacted the server in the last 90
seconds):

| Choice | Effect |
|---|---|
| *To every computer* (default) | The alarm also goes to every computer |
| *To fallback recipients* | The alarm also goes to the chosen fallback recipients, e.g. a group *Facilities* |
| *Only flag it* | The alarm is only flagged |

If still nobody sees it, the alarm under **Messages** shows "Nobody online sees this alarm!", the server log has
`NOBODY online would see it`, and a connected service provider sees it in the hub.

### Escalation

While nobody takes care of it, the alarm can reach more people step by step. Under *If nobody responds*,
**+ Add step** adds up to ten steps, each with minutes (from when it was raised) and recipients
or *to every computer*. Example:

| Step | After | To |
|---|---|---|
| 1 | 2 min | group *Facilities* |
| 2 | 5 min | group *Management* |
| 3 | 10 min | every computer |

As soon as someone confirms **I'll take care of it**, escalation stops. Steps reached are listed with the alarm
under **Messages**.

### Rules: other recipients depending on who raises it

From version 0.10.0. Under **Rules → Silent alarm → New rule** you decide that an alarm goes to other
recipients depending on who raises it – for example from the HR department only to management.

| Field | Meaning |
|---|---|
| *Who raises it?* | Entra groups and users, AD groups, OUs, users, notification groups, computers or computer patterns. **One** match is enough |
| *Who gets it at once?* | Who sees the alarm. A new rule has no recipients yet: choose some, or *Everyone* on purpose |
| *If none of the recipients is online*, *If nobody responds* | *As “For everyone else”* or own values for this rule |
| *Text of the message* | Empty = texts of *For everyone else* |
| *Active* | Switched off, the rule stays in the list but does not apply |

- The **first** switched-on rule that fits applies, from top to bottom; change the order with **↑ Up** and
  **↓ Down** at the chosen rule. Without a match, *For everyone else* applies. At most 5000 rules; keywords and a filter keep large lists manageable, and rules can be
  [exported and imported as JSON](rules-import-export.md) (from 0.11.0). A rule behind a wider one is marked
  [*Never applies*](rules-import-export.md#rules-that-never-apply).
- **Recommended: user groups.** Computer names do not help on terminal servers, because the client reports the name of the
  server there.
- An open alarm keeps the recipients, escalation and fallback it was raised with, even if you change or delete the rule
  afterwards. Who belongs to a group, however, is always determined anew.
- **Messages** shows for every alarm which rule applied.
- Key combination, cooldown, limits and "I'll take care of it" are the same for all alarms.
- A notification group used by the silent alarm, one of its rules or a monitoring rule cannot be deleted. Rules follow
  when it is renamed.
- **Entra groups as source** need a verified Entra account. Clients from 0.10.0 send it when raising the alarm; for older
  ones the account last verified for the same user at that computer counts. If it cannot be verified, the rule does not fit
  and the next one that does, or *For everyone else*, applies: the alarm **always** goes out.

> **Confidential alarms:** with a rule, too, an alarm can go to **every** computer – when no all-clear follows within five
> minutes of "I'll take care of it", and with the setting *To every computer* when none of the recipients is
> online. The latter is the default; for such rules choose own fallback recipients or *Only flag it*.
> *How this alarm runs* says whether the alarm stays with the chosen recipients.

**Which rule applies?** Enter computer and user and press **Check**: Notiflag shows the rule, recipients, escalation and
fallback without sending anything. Without a user, the one seen last at the computer counts. It uses what is saved.
**Raise test alarm** beside it sends a [test alarm](#test) from there.

Under *Settings → Bar and sounds* you can also choose a sound, and under *Labels in front of the title* a label, for the silent alarm.

**Choosing the key combination:** it must contain Ctrl, Alt or Win, and two modifiers with a character key – so normal
typing and shortcuts such as Ctrl+C keep working. Pick one nobody presses by accident and no other program uses.
Characters such as `Ü` exist only on matching keyboard layouts.

## What recipients see

- A **violet** message with its own label.
- It stays visible: with other messages at the same time the alarm keeps the left part of the bar (40 %), the others
  rotate on the right.
- It also shows over full-screen windows and over a Remote Desktop session in mode *Hide*.
- Users cannot dismiss it. It ends when an admin gives the all-clear under **Messages**, the service provider ends it in
  the hub, or the configured time runs out. The bar then briefly shows **All-clear** in green (Windows client from
  0.11.0; older ones show "Resolved").

## I'll take care of it

A recipient clicks the violet alarm on their bar (the pointer turns into a hand there) and confirms "Will you
take care of this alarm?". All recipients then see the alarm in a calmer violet with "maier (PC-HAUS-01) is on
it" in front. The first to confirm takes it; the alarm stays until someone resolves it. The person who raised it
sees nothing of this.

Two minutes after taking it, the bar shows "Click: send all-clear" **only to the one who took it**. A click and
the confirmation end the alarm for everyone, so whoever was on site can give the all-clear themselves. Without an
all-clear **five minutes** after taking it, the claim lapses: the alarm goes to **every** computer again in the
strong violet and can be taken anew. **Messages** then shows "no all-clear after taking care of it – sent to
everyone again".

The texts (“Click: I'll take care of it”, “{user} is on it”, “Click: send all-clear” and both questions) can be
changed under **Settings → Silent alarm → Rarely needed**, for example “Click: COMING!!!”. Empty
keeps the standard text in the server language.

Administrators take it at the very top of **Messages** with **I'll take care of it**; the service provider sees in the
hub who took it. Clients before 0.7 keep showing the alarm without claiming.

## Test

**Test alarms** run through everything – recipients, "I'll take care of it", fallback, escalation – but say
"TEST ALARM –" (in the server language) in the title, do not count as alarms in the hub and never hold up a real alarm (an open test alarm
from the same computer ends when a real one comes; cooldown and limit leave tests out). Under
**Settings → Silent alarm → Rarely needed**:

- **Raise test alarm** (also under **Rules → Silent alarm**): Notiflag asks first and names the recipients, because the test
  alarm goes to real people. It runs as if from a chosen computer (its client has to be running). For the
  [rules](#rules-other-recipients-depending-on-who-raises-it), the user last signed in there counts – not you; **Messages** says "checked as …".
- **Drill: test mode for 60 minutes**: every alarm raised with the key combination is a test alarm in that time –
  for practising with the real key combination. **End test mode** switches back earlier.

Without a test alarm:


1. Switch it on, recipients = a test group with your own PC (not the one where you press the keys).
2. Press the combination on a second PC. Nothing appears there.
3. Your PC shows the violet message; at the very top of **Messages** it is listed with origin *silent alarm*.
4. **Resolve**.

If the combination does not work on a PC, the reason is in `%LOCALAPPDATA%\Notiflag\client.log` (for example: already
used by another program, or the character is missing from the keyboard layout).

## Limits against false alarms and floods

- While an alarm from a session is open, pressing again there changes nothing.
- The client ignores a second press within 10 seconds.
- From the moment an alarm is raised, the server ignores further alarms from the same session for the configured
  cooldown (default 5 minutes), even if the first one has ended. From 0.14 on it does not apply to test alarms.
- At most 5 alarms per 10 minutes per server; further ones are refused and logged.
- If the server is unreachable, the client retries for about a minute.

## Special cases

- **Remote Desktop in full screen:** keys go to the remote session. If the client is installed on the session host, it
  raises the alarm there.
- **Where is the person?** For an alarm from a Remote Desktop session, from 0.14 on the message names the computer **in front of
  it**, because that is where help is needed: "LAPTOP-7 (via TS-01)". Windows reports the name. If it is not known (some
  browser-based access) or the client is older, only the terminal server is named.
- **Their own screen stays silent**, from 0.14 on also on the computer in front of the session. The other way round, if that
  computer catches the key combination itself, the same user's session on the terminal server stays silent. Limit: if they are
  signed in there with another account and that account is a recipient, they see the alarm in the session.
- **Terminal servers:** when several users are signed in to one computer at the same time, the alarm stays hidden only from
  the person who raised it, on all their devices. Colleagues on the same server see it if they are recipients. Up to 0.9
  nobody on that server saw it.
- **Shared accounts:** if several people work on a terminal server with the same user name, they are one person to Notiflag
  and do not see each other's alarms. Give everyone their own account there.
- **Older clients** show alarms in the outage colour and let them rotate like other messages.
- **Service provider with a hub:** the provider sees active alarms with title, id and time and can end them –
  regardless of the setting for messages from the provider. Rules and their recipients are not visible to them.

## Privacy and records

- Every alarm is a message with origin `alarm:<user>@<computer>` and is kept like other messages for `RETENTION_DAYS`.
- Every accepted, repeated, limited or refused press is written to the server log with user, computer and sender
  address (`X-Forwarded-For` from the reverse proxy).
- User and computer names are reported by the client itself; they are not cryptographically verified. The server only
  accepts computers that have connected in the last 30 days.
- The title usually contains the user name. Inform users before switching the silent alarm on and, where applicable,
  involve your data protection officer and works council.

More on the security model: [Security and privacy](security-and-privacy.md).
