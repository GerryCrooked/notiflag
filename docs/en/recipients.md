---
id: recipients
title: Recipients
seo_title: Choose recipients and groups – Notiflag Docs
description: Send messages to everyone or target specific computers by name pattern, AD groups, OUs, individual users or notification groups.
lang: en
slug: recipients
order: 7
---

# Recipients

Without recipients a message goes to **everyone**. Otherwise every computer and every user that at least one of the
chosen recipients matches sees it.

## Kinds of recipients

| Kind | Example | Matches | Needs |
|---|---|---|---|
| **Computer** | `PC-RECEPTION-01` | exactly this computer; picked from the computers seen in the last 30 days | – |
| **Computer pattern** | `PC-ACC-*`, `TS0?` | computer names; `*` = any number of characters, `?` = exactly one, case-insensitive | – |
| **Notification group** | *Accounting* | everything the group contains | – |
| **Group** | `CN=Accounting,OU=Groups,DC=example,DC=local` | members of the AD group, through nested groups as well | Active Directory |
| **OU** | `OU=Site Ulm,DC=example,DC=local` | users in this OU and below | Active Directory |
| **User** | `anna` | exactly this sign-in name (`sAMAccountName`) | Active Directory |
| **Entra group** | *Sales* | members of the Entra group, through nested groups as well | Entra ID |
| **Entra user** | *Anna Example* | exactly this Entra account | Entra ID |

In the form you choose the kind and type the start of the name; Notiflag suggests matching computers, groups, OUs,
users and notification groups. For Entra, type at least two characters of the name and tick the results; the object ID
is stored, so renaming in Entra does no harm. At most 50 recipients per message.

**Good to know:**

- Computer patterns compare the **computer name** the client reports – on a terminal server that is the name of the
  terminal server.
- Nested groups count, for AD since version 0.9.0.
- Entra recipients only match computers with a **verified** Entra account: client 0.9.0 or later on an Entra-joined PC
  (see [Entra ID](entra-id.md)). Entra device groups are [not possible](entra-id.md#no-device-groups).
- Users, groups and OUs only work if the signed-in Windows user is found in the directory (see [Active
  Directory](active-directory.md)).

## Notification groups

A notification group bundles any recipients under one name – for example *Accounting* = OU Accounting + computers
`PC-ACC-*` + user `boss`.

**Computers → Groups → New group**: name, members (the same kinds as above), **Create**.
The group can then be chosen as recipient for every message, rule and source.

Why groups?

- Membership is maintained in one place; rules and sources stay unchanged.
- A new name applies everywhere at once: in settings, rules, sources and all messages that are running, planned
  or waiting for approval. Messages in the history that are over keep the old name.
- With a [hub](service-provider-hub.md) your service provider sees only the **names** of the groups you
  [share](service-provider-hub.md#share-groups-with-the-provider) and can address them – who is in them is your decision.
- The [silent alarm](silent-alarm.md) typically goes to a group such as *Reception and facilities*.

Beside the members you see **where the group is used**, with the way to every rule, source, setting and open message.
A group can only be deleted once it is not used anywhere: not in the settings, in no rule, no source and no open
message. Otherwise the error names the place. If a source from an older version still names a group that no
longer exists, the card of the source shows a warning; choose its recipients again.

## Where recipients are set

| Place | Effect |
|---|---|
| Send a message by hand | Recipients of this message |
| Rule (monitoring) | Recipients of every message the rule matches |
| Source → *Recipients* | Recipients of this source's messages without a matching rule |
| Silent alarm | Who sees the alarm |
| Service provider's hub | Everyone at your organisation or a notification group you have shared |

Recipients decide **who is shown** a message – not who could read it. Confidential information does not belong in
messages (see [Security and privacy](security-and-privacy.md)).
