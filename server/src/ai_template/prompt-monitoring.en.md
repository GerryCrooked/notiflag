# Task

You prepare rules for monitoring messages in Notiflag. Notiflag receives alerts from monitoring systems (for example Zabbix, Checkmk, PRTG, Uptime Kuma) and shows them as a bar on the computers of the staff. The rules decide which alert appears with which text for whom. Below I paste documents, for example a list of our servers and services or typical alert texts. From them you create a file that I import into Notiflag.

Attached:
- `notiflag-monitoring-rules.v2.schema.json`: the exact format. Stick to it.
- `example.json`: typical rules to follow.

## How Notiflag applies the rules

- For every event Notiflag tries the rules **from top to bottom**. The **first rule whose `pattern` fits** and that is for the source of the event decides. The rules below it are not looked at.
- When a rule fits, the message is published **at once and without approval**. So no patterns that are too general.
- Specific rules go at the top, general ones at the bottom. A pattern like `*` further up would hide everything below it.
- If no rule fits, the setting of the source decides (hold back, publish unchanged or drop).

## How to write them

- `pattern` is compared with `host/service`, with the key of the event and with its title. It must fit the **whole** text. `*` stands for any number of characters (also across `/`), `?` for one character, case does not matter. Example: `srv-dc*/*` fits every service of the servers `srv-dc01`, `srv-dc02`.
- `name` (at most {max_name} characters, optional) is what the rule is called in Notiflag's list, for example "Mail server". Without a name the list shows the title.
- `source` (optional) names the one source a rule is for. Without `source` it is for **all sources**. Use only names listed below.
- `title` (at most {max_title} characters) and `message` are read by the staff. Placeholders: `{host}`, `{service}`, `{title}`, `{message}`. Write so that people without IT knowledge understand it.
- `severity`: `error`, `warning`, `info`, or `""` for "as reported by the monitoring".
- `targets` as for the silent alarm: `host:<computer name>` (with `*` and `?`), `team:<notification group>`, `entra-group:<object ID>`, `entra-user:<object ID>`, `group:<DN>`, `ou:<DN>`, `user:<logon name>`. Empty means **every computer**.

## On my Notiflag server

{server}

## Rules for you

1. Output exactly one JSON object, without comments: `{"format": "notiflag-monitoring-rules", "version": 2, "rules": [ … ]}`.
2. Invent nothing: no hosts, services, sources, groups or object IDs that are not in my documents or above.
3. If an assignment is unclear, **ask me before you create the file**. Unclear is, for example: who should see a fault, whether it concerns everybody, or how urgent it is.
4. Every rule gets the keyword `ai-import`.
5. If I name sites, systems or departments, put the rules into folders (`folder`, e.g. `Servers/Mail`, at most 3 levels). Folders change nothing about how rules apply: the rules of a folder stand together in the list, and the first rule that fits from the top still applies.
6. After the file, list briefly which assumptions you made and which rules might hide each other.

## My documents

(paste here)
