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
| *Title* | standard text of the language, in English "Silent alarm from {user} at {computer}" | `{user}` and `{computer}` are replaced. Empty follows the server language |
| *Message* | standard text of the language, in English "Please check on them now." | What recipients should do. Empty follows the server language |
| *Recipients* | everyone | Best a [notification group](recipients.md#notification-groups) such as *Reception and facilities* |
| *Ignore repeats for (s)* | 300 | After an alarm ends, further presses from the same session are ignored this long |
| *End after (min, 0 = when resolved)* | 0 | 0 = the alarm stays until someone resolves it |

### If none of the recipients is online

*If none of the recipients is online* decides what happens when, at the time of the alarm or later while it is
open, no computer among the recipients is reachable (its client has not contacted the server in the last 90
seconds):

| Choice | Effect |
|---|---|
| *Send it to every computer* (default) | The alarm also goes to every computer |
| *Also send it to these fallback recipients* | The alarm also goes to the chosen fallback recipients, e.g. a group *Facilities* |
| *Send it nowhere else* | The alarm is only flagged |

If still nobody sees it, **Messages → Active** shows "Nobody online sees this alarm!" in red, the server log has
`NOBODY online would see it`, and a connected service provider sees it in the hub.

### Escalation

While nobody takes care of it, the alarm can reach more people step by step. Under *Escalation while nobody takes
care of it*, **+ Add step** adds up to ten steps, each with minutes (from when it was raised) and recipients –
*also to these recipients* or *to every computer*. Example:

| Step | After | To |
|---|---|---|
| 1 | 2 min | group *Facilities* |
| 2 | 5 min | group *Management* |
| 3 | 10 min | every computer |

As soon as someone confirms **I'll take care of it**, escalation stops. Steps reached are listed with the alarm
under **Messages → Active**.

Under *Sounds* you can also choose a sound, and under *Labels in front of the title* a label, for the silent alarm.

**Choosing the key combination:** it must contain Ctrl, Alt or Win, and two modifiers with a character key – so normal
typing and shortcuts such as Ctrl+C keep working. Pick one nobody presses by accident and no other program uses.
Characters such as `Ü` exist only on matching keyboard layouts.

## What recipients see

- A **violet** message with its own label.
- It stays visible: with other messages at the same time the alarm keeps the left part of the bar (40 %), the others
  rotate on the right.
- It also shows over full-screen windows and over a Remote Desktop session in mode *Hide*.
- Users cannot dismiss it. It ends when an admin resolves it under **Messages**, the service provider ends it in the
  hub, or the configured time runs out.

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
changed under **Settings → Silent alarm → Texts on the recipients' bars**, for example “Click: COMING!!!”. Empty
keeps the standard text in the server language.

Administrators take it under **Messages → Active** with **I'll take care of it**; the service provider sees in the
hub who took it. Clients before 0.7 keep showing the alarm without claiming.

## Test

**Test alarms** run through everything – recipients, "I'll take care of it", fallback, escalation – but say
"TEST ALARM –" (in the server language) in the title, do not count as alarms in the hub and never hold up a real alarm (an open test alarm
from the same computer ends when a real one comes; cooldown and limit leave tests out). Under
**Settings → Silent alarm → Test alarms**:

- **Raise test alarm**: as if from a chosen computer (its client has to be running).
- **Drill: test mode for 60 minutes**: every alarm raised with the key combination is a test alarm in that time –
  for practising with the real key combination. **End test mode** switches back earlier.

Without a test alarm:


1. Switch it on, recipients = a test group with your own PC (not the one where you press the keys).
2. Press the combination on a second PC. Nothing appears there.
3. Your PC shows the violet message; under **Messages → Active** it is listed with origin *silent alarm*.
4. **Resolve**.

If the combination does not work on a PC, the reason is in `%LOCALAPPDATA%\Notiflag\client.log` (for example: already
used by another program, or the character is missing from the keyboard layout).

## Limits against false alarms and floods

- While an alarm from a session is open, pressing again there changes nothing.
- The client ignores a second press within 10 seconds.
- After an alarm ends, the server ignores further presses from the same session for the configured cooldown (default
  5 minutes).
- At most 5 alarms per 10 minutes per server; further ones are refused and logged.
- If the server is unreachable, the client retries for about a minute.

## Special cases

- **Remote Desktop in full screen:** keys go to the remote session. If the client is installed on the session host, it
  raises the alarm there – with the session host's name as computer.
- **Terminal servers:** "nothing shown on the raising computer" applies to every session on that server.
- **Older clients** show alarms in the outage colour and let them rotate like other messages.
- **Service provider with a hub:** the provider sees active alarms with title, id and time and can end them –
  regardless of the setting for messages from the provider.

## Privacy and records

- Every alarm is a message with origin `alarm:<user>@<computer>` and is kept like other messages for `RETENTION_DAYS`.
- Every accepted, repeated, limited or refused press is written to the server log with user, computer and sender
  address (`X-Forwarded-For` from the reverse proxy).
- User and computer names are reported by the client itself; they are not cryptographically verified. The server only
  accepts computers that have connected in the last 30 days.
- The title usually contains the user name. Inform users before switching the silent alarm on and, where applicable,
  involve your data protection officer and works council.

More on the security model: [Security and privacy](security-and-privacy.md).
