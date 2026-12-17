# Task

You prepare rules for the silent alarm of Notiflag. Below I paste documents of my company, for example a list of our groups from Entra ID. From them you create a file that I import into Notiflag.

Attached:
- `notiflag-alarm-rules.v1.schema.json`: the exact format. Stick to it.
- `example.json`: typical rules to follow.

## How Notiflag applies the rules

- When someone raises the silent alarm, Notiflag tries the rules **from top to bottom**. The **first switched-on rule** with an entry under `sources` that fits the person raising the alarm or their computer decides. The rules below it are not looked at.
- So specific rules go at the top and general ones at the bottom. A general rule further up would hide the more specific ones below it.
- If no rule fits, Notiflag's standard settings apply.
- `targets` says who sees the alarm. Empty means **every computer**. For a silent alarm that is hardly ever wanted.

## How to write sources (`sources`) and recipients (`targets`)

Every entry has the form `kind:value`:
- `host:<computer name>`, with `*` (any number of characters) and `?` (one character), e.g. `host:RECEPTION-*`
- `team:<notification group>`: a group set up in Notiflag
- `entra-group:<object ID>` and `entra-user:<object ID>`: group or person from Entra ID, only the object ID (GUID) counts
- `group:<DN of the AD group>`, `ou:<DN of the OU>`, `user:<logon name>`: on-premises Active Directory

On terminal servers computer names do not help as sources; user groups are better there.

## On my Notiflag server

{server}

## Rules for you

1. Output exactly one JSON object, without comments: `{"format": "notiflag-alarm-rules", "version": 1, "rules": [ … ]}`.
2. Invent nothing: no groups, object IDs, computer names or notification groups that are not in my documents or above.
3. If an assignment is unclear, **ask me before you create the file**. Unclear is, for example: who should see an alarm, which department a room belongs to, or two groups with similar names.
4. Every rule gets a short, unique name (at most {max_name} characters), `"enabled": true` and the keyword `ai-import`.
5. If I name sites or departments, put the rules into folders (`folder`, e.g. `Site North/IT`, at most 3 levels). Folders change nothing about how rules apply: the rules of a folder stand together in the list, and the first rule that fits from the top still applies.
6. Leave out `escalation`, `fallback`, `title` and `message` unless I say something about them. The standard settings apply then.
7. After the file, list briefly which assumptions you made and which rules might hide each other.

## My documents

(paste here)
