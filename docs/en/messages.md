---
id: messages
title: Messages
seo_title: Send messages: outage, notice, all clear – Notiflag Docs
description: Write, schedule, approve and resolve messages – and when outage, degraded or notice is the right severity for what is going on.
lang: en
slug: messages
order: 6
---

# Messages

A message is what the bar shows: a title, optionally a text, a severity and the recipients. It comes from an admin,
from monitoring, from the service provider's hub or as a silent alarm.

## The Messages page

The top says in words what is going on, for example "All quiet" or "An outage is on screen". Below it is the last event
of every source.

| Section | Content |
|---|---|
| **Silent alarm** | Open [silent alarms](silent-alarm.md) are at the very top |
| **What is going on?** | Send a message by hand: a click or the first letter unfolds the form |
| **This is how it looks right now** | The bar as the desks show it. Several messages take turns, silent alarms only stand in the list. As soon as you write, it shows your message |
| **On screen now** | What is shown right now, as it looks on the bar |
| **Needs you** | Messages from monitoring or your service provider that wait for approval and that nobody sees yet |
| **Planned** | What appears only at a later time |
| **Recently resolved** | The last 15 resolved, called off or discarded messages |

On a new server the page leads to the first message from your monitoring in three steps: connect a computer, connect a
source, create a rule. Once all three are done, the box disappears.

Every row shows who created, approved and resolved the message and whom it is for. From 0.14 on it also says on how many
desks it **arrived**: the server has delivered it there. Notiflag does not know whether anyone has read it. Silent alarms
and messages from older versions have no number.

## Write a message

**Messages → Send a message by hand**:

| Field | Notes |
|---|---|
| **Title** | At most 120 characters. Large on the bar – short and clear to users: "E-mail is disrupted" |
| **Message** | Optional, at most 1500 characters. What users should know or do: "We are working on it. No need to open tickets." |
| **Severity** | Outage, Degraded or Notice (see below) |
| **Who should see it?** | **Everyone**, a [favourite](recipients.md#favourites) or a notification group as a tile, or through the search: more notification groups, computers and patterns such as `PC-WAREHOUSE-*`, with Active Directory or Entra ID also groups, OUs and users. See [Recipients](recipients.md) |
| **Schedule** (optional) | *Show from* and *Resolve automatically at* |

Beside the form you see what the message will look like on the bar.

**Send** – the message is on the screens in about a second. Nobody is chosen in advance: while the title or a recipient is
missing, the button is locked and says what is missing. For **Everyone** Notiflag asks first. With *Show from* in the future the button
says **Schedule**. If you call off a planned message before it begins, it appears on no screen, not even as "Resolved".

From 0.14 on the button says how many this reaches right now: "Send to 38 desks" (see
[How many desks?](recipients.md#how-many-desks)).

Do not put confidential information in messages: the recipients decide which computers show a message – anyone with
the client token could read it (see [Security and privacy](security-and-privacy.md)).

## Severities

| Severity | Colour | For |
|---|---|---|
| **Outage** | Red | Something does not work: e-mail, ERP, internet |
| **Degraded** | Orange | Works, but slowly or partly |
| **Notice** | Blue | Planned maintenance, information |
| **Resolved** | Green | Shown automatically when a message is resolved |
| **Silent alarm** | Violet | Only for [silent alarms](silent-alarm.md) |

The labels in front of the title ("Outage", "Notice" …) can be changed under *Settings → Bar and sounds →
Rarely needed → Labels in front of the title*.

## Schedule

- **Show from**: the message appears only at this time. Until then it is listed under *Planned* with "Show from …";
  **Call off** takes it back.
- **Resolve automatically at**: at this time it is resolved, as if someone had clicked *Resolve*.

Example maintenance window: title "ERP unavailable today 8–9 pm", Notice, *Show from* 8:00 am, *Resolve
automatically at* 9:00 pm.

## Change a message on screen

From 0.14 on **Change** alters the title, message, severity and end of a message that is on screen or planned, and for a
planned one also the start. The new text appears on the screens at once, without "Resolved" and without another sound.
The message says who changed it last, and when.

- **Recipients** cannot be changed. End the message and send a new one.
- A message from **monitoring** still ends when monitoring reports the recovery. Repeated alerts do not overwrite your
  text.
- **Silent alarms** and messages from the **service provider** cannot be changed. On a hub the same goes for messages that
  have already gone to customers.
- If another admin has changed the same message meanwhile, saving shows you what it says now. Take that over, or replace
  it with what you have entered.

If you had begun another message, it is back in the form afterwards.

## Templates

From 0.14 on there are **templates** above the title for messages that come up again and again. A click fills in title,
message, severity and recipients. Nothing is sent until you click **Send**. If you have already typed something, Notiflag
asks before replacing it.

**Manage templates** is where you create, change, sort and delete them:

- At most 50, the same for every admin. The first 8 are buttons, the others are in a list beside them.
- A template **without recipients** means "choose when sending", not "everyone".
- New servers start with five examples: email, internet, telephone, printers and maintenance. On existing servers
  **Add examples** brings them in.

## Use a message again

**Use again** on a message that is over (from 0.14 on) fills the form with its text, severity and recipients, without
the schedule. A recipient that no longer exists is left out, and the form names it. If nobody is left, you choose again.
The same goes for templates.

## Approve and discard

Messages from monitoring without a matching rule – depending on the source's setting – and messages from the
service provider – depending on *Messages from your service provider* – land under **Needs you**. Nobody
sees them there yet.

- **Publish**: the message appears right away.
- **Adapt…** (from 0.14 on, only alerts from monitoring): opens the alert in the form, see below.
- **Make a rule from it**: creates a [rule](monitoring.md), so that the same alert does not wait next time.
- **Discard** (asks first): a message from monitoring is deleted; if monitoring reports the same problem again later, a new one is
  created. A message from the service provider stays as *discarded* in the history and does not come back, even while
  the provider keeps it active.

If the recovery arrives before anyone approved, the message disappears by itself.

### Adapt before approving

From 0.14 on. With **Adapt…** you change title, message, severity and recipients, also with a template. Then:

- **Send and create a rule**: sends the message and creates a rule for the source of the alert. Under **The new rule applies
  to** you choose how far it reaches, with the pattern beside it. The rule takes over the severity, the recipients and the
  texts you changed; texts left unchanged come from each alert. Message and rule succeed together or not at all.
- **Send this time only**: creates no rule. The next alert of this kind waits again.

If a rule already covers the alert, it is named there and no second one is created. If the alert is over, discarded or
approved by somebody else meanwhile, the form says so: nothing is sent and no rule is created. Messages from the service
provider can only be published or discarded.

## Resolve

**Resolve** on a message on screen: the bar turns green with the message's title and disappears after the configured
time (*Show "Resolved" for*, default 90 seconds). Monitoring resolves its own messages as soon as the problem is
fixed; you can still resolve them by hand at any time.

## Who did what?

Every message records who created it and – where applicable – who approved and resolved it:

| Shown as | Origin |
|---|---|
| user name or `admin` | An admin in the web UI |
| *monitoring* + name of the source | A monitoring system |
| *API* | A script with the `ADMIN_TOKEN` |
| *service provider* | The service provider's hub |
| *silent alarm* | A user with the key combination |
| *schedule* | Automatically at the scheduled end |

Resolved messages are kept for `RETENTION_DAYS` days (default 90).

## Messages from a script

```bash
curl -X POST https://status.example.com/api/admin/incidents \
  -H "Authorization: Bearer $ADMIN_TOKEN" -H 'Content-Type: application/json' \
  -d '{"title":"Maintenance tonight","message":"ERP offline 8-9 pm","severity":"info","targets":["host:PC-ACC-*"]}'
```

Monitoring systems have their own webhooks that resolve messages too – see [Connect your monitoring](monitoring.md). All fields:
[API](api.md).
