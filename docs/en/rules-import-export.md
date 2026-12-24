---
id: rules-import-export
title: Import and export rules
seo_title: Import and export rules as JSON, with AI prompt templates
description: Export rules of the silent alarm and of monitoring as JSON, prepare thousands of rules with a script or an AI assistant and import them after a check.
lang: en
slug: rules-import-export
order: 20
---

# Import and export rules

From version 0.11.0. Both kinds of rules can be saved as a JSON file, edited and imported again:

- [Rules of the silent alarm](silent-alarm.md#rules-other-recipients-depending-on-who-raises-it): who raises the alarm decides who gets it.
- [Rules for monitoring events](monitoring.md#rules): the alert decides what users read and who reads it.

That way you keep a copy before a big change, move rules from a test server to the live one, or prepare many rules at once:
with a spreadsheet, a script or an AI assistant. Further down are [prompt templates](#prompt-templates-for-ai-assistants)
for this.

## Limits, keywords, filter

- At most **5000 rules of each kind**. The first rule that fits applies, from top to bottom.
- Every rule can carry up to **10 keywords**, for example `site-north`, `kritis` or `import-2026-12-15`: lower-case letters,
  digits, `-`, `_` and `.`, at most 40 characters each.
- The filter above each list searches names, patterns, texts, recipients and keywords. Several words must all fit.
  `tag:site-north` shows only rules with exactly this keyword; clicking a keyword in the list does the same.
- **Delete all shown** deletes everything the filter shows, after a question. Together with the keyword of an import
  (see below) this removes the rules of one import in one step. To get a list back as it was, use
  [Undo](#undo-and-earlier-states).
- Lists longer than 50 rows have pages. Change the order with ↑ and ↓, with **Move to…**, by dragging or with Alt+↑ and
  Alt+↓ (see [Folders](#folders)); for big changes export, edit and import again.

## Folders

From version 0.12.0. Rules can be put into folders, for example by site or department, with sub-folders up to **3
levels** (`Site North/IT`). Folders open and close. **Open all** and **Close all** work on the whole list, and the state
is kept in your browser.

**The first rule that fits, from top to bottom, still applies.** The tree is evaluated as it reads fully opened. The
running number of each rule is its place in that order, also inside a folder. The rules of a folder always stand
together, and a folder stands where its first rule is. A rule put into a folder goes to its end, unless you choose
“At the start” in **Move to…**.

- **Create a folder:** fill in the field **Folder** in the form of a rule, or put a rule into a new folder with
  **Move to…**. A folder exists as long as a rule is in it and has no state of its own.
- **Move:** rules and whole folders with ↑ and ↓ within their folder, with **Move to…** into another folder (to its
  start or its end), by dragging (onto a rule: in front of it; onto the upper half of a folder: in front of it; onto the
  lower half: to its end) or with Alt+↑ and Alt+↓. If the list has several pages, bars appear above and below the
  list while dragging: holding the rule on one for a moment turns the page. At the edge of the list or the
  window it scrolls along. If rules would then [never apply](#rules-that-never-apply), Notiflag asks first and
  names them. The buttons stand at the chosen rule, those of a folder in its menu **Folder**.
- **Closed folders** show the places of their rules, how many there are, how many are switched off and how many never
  apply.
- The **filter** opens folders that hold matches.
- The menu **Folder** of a folder has: turn all on or off, add a keyword, export, rename, delete. Renaming to the name of
  a folder that exists puts both together, after asking. The same (except
  renaming) exists for all rules a filter shows. Switching a folder off means switching its rules off. Turning on and
  off, keywords and deleting can be [undone](#undo-and-earlier-states).
- Keywords stay as well: folders decide place and order, keywords help finding.

From 0.12.0, monitoring rules can be switched off and on like those of the silent alarm. A rule switched off is
skipped.

After the update to 0.12.0, all existing rules are outside any folder, in the same order as before.

## Rules that never apply

The first rule that fits wins. A rule further down never applies when an enabled rule above it already takes everything
it would take. The list then shows at that rule: *Never applies: rule 1 “Reception” comes first*, with a button to jump to
rule 1. The same warning appears after saving and in the import preview. It blocks nothing: maybe the order is meant to
change next.

Only certain cases are reported:

- **Monitoring**: an earlier pattern matches everything a later one matches, for example the same pattern, `*` before
  everything else, or `mail*` before `mail01/*`. The earlier rule must be for the same source or for all
  sources.
- **Silent alarm**: every source of the later rule is covered by a source of the earlier one: the same user, AD group,
  Entra ID group or user, an OU or one above it, or a computer pattern that includes the later one (`PC-RECEPTION-*`
  before `PC-RECEPTION-01`). Notification groups count with their members. Switched off rules are left out.
- Where it depends on who belongs to a directory group (an AD or Entra ID group before a single user), there is no
  warning: Notiflag cannot know for certain.

## Export

**Import and export → Export** under **Rules → Silent alarm** or **Rules → Monitoring** downloads
`notiflag-alarm-rules-<date>.json` or `notiflag-monitoring-rules-<date>.json`:

```json
{
  "format": "notiflag-alarm-rules",
  "version": 1,
  "exported_at": "2026-12-15T09:30:00Z",
  "exported_by": "Notiflag 0.11.0",
  "names": { "entra-group:3f2a…": "HR" },
  "rules": [
    {
      "id": "6c1e…", "name": "HR to management", "enabled": true, "tags": ["hr"],
      "sources": ["entra-group:3f2a…"], "targets": ["team:Management"],
      "escalation": null, "fallback": "off", "fallback_targets": [],
      "title": null, "message": null
    }
  ]
}
```

`names` only helps reading: it holds the display names of Entra ID groups and users. On import only the GUID counts.

The file contains group names, user names and computer patterns of your organisation. Keep it like other configuration
data, and only hand it to an AI service your organisation allows for such data.

From 0.14 on, files with monitoring rules have version 2. The file gives the source of a rule by its **name**, because the
internal id differs on every server. A server before 0.14 refuses such files, so that a rule for one source does not
become one for all there. Rules of the silent alarm stay at version 1.

## Import

**Import…** reads a file and lets the server check it **without storing anything**. You see how many rules the file
holds, how many there will be afterwards, and every problem with the number of the rule in the file, for example an
unknown notification group or source, a rule name that exists twice or a recipient kind the server does not know (AD kinds need
`AD_ENABLED=yes`, Entra kinds `ENTRA_ENABLED=yes`).

| Option | Meaning |
|---|---|
| **Update existing rules, add new ones at the end** (default) | Rules the file names are updated and keep their place; new ones go to the end; all others stay as they are |
| **Also delete rules that are not in the file** | Only with the update, off. The preview names them first |
| **Add after the existing rules** | The rules of the file are added at the end, with new ids. Names must not exist yet |
| **Replace all rules** | The file becomes the complete list. Rules with an `id` keep it. Asks first, with the number of rules that go |
| **Keyword for every imported rule** | Proposed: `import-<date>`. Find the imported rules again with `tag:import-…`. With the update only new rules get it |

### Updating from a file

How to bring in a revised file without building the list again:

- **Matching**: silent alarm rules by **name**, monitoring rules by **pattern and source**
  (before 0.14 by pattern only), both without case. The `id` does not
  count. A name, or a pattern with the same source, that is there more than once – in the list or in the file – is a problem: which rule is meant
  is not guessed.
- **Preview**: "x new, x changed, x unchanged, x dropped". *What changes* shows each field of each rule with its old and
  new value, *Not in the file* the rules the file does not name.
- **Keywords**: an updated rule gets the keywords of the file. Keywords of earlier imports (`import-…` and the keyword of
  this import) stay. That is why importing the same file a second time reports "0 new, 0 changed" and changes nothing.
- **Changed in between**: if someone changed the list after the preview, *Apply* stores nothing; the preview is made again
  for you to look at.

**Apply** is only possible when there is no problem: an import is stored completely or not at all. Changes apply at once
to new alarms and events; open alarms keep the rule they were raised with.

Accepted are an exported file and the bare list of rules (`[ {…}, {…} ]`). A file of the other kind is refused, and so is
one from a newer Notiflag version. Files of version 1 can still be read; their monitoring rules are for all sources.

## Undo and earlier states

Before every import, every **Delete all shown** and every deleted rule, the server saves the list as it was. The message
after the change has an **Undo** button. **Earlier states…** lists the last **10 states** of each list with time, what
changed the list afterwards, the number of rules and who made the change; **Restore** puts one back.

- A restore brings back the list exactly: the rules with their order, keywords and on/off.
- The current list is saved first, so a restore can itself be undone.
- If a state names a notification group that was deleted or renamed since, nothing is changed. The message names the
  groups; create them again under **Notification groups**, then restore.
- If the source of a rule no longer exists, the rule comes back all the same, marked *Source missing*.
- A change that leaves the list as it was (for example an update from the same file) saves no state.
- States are stored in the database and survive a restart. Each list keeps its own 10; older ones go.

## File format

The complete description, also for AI assistants and validators, is in the JSON schemas:

- Silent alarm: [`notiflag-alarm-rules.v1.schema.json`](https://raw.githubusercontent.com/GerryCrooked/notiflag/main/docs/schemas/notiflag-alarm-rules.v1.schema.json)
- Monitoring: [`notiflag-monitoring-rules.v2.schema.json`](https://raw.githubusercontent.com/GerryCrooked/notiflag/main/docs/schemas/notiflag-monitoring-rules.v2.schema.json)

**Rule of the silent alarm**

| Field | Meaning |
|---|---|
| `name` | Required, unique (case-insensitive), at most 60 characters |
| `enabled` | `true` or `false`. **Left out, the rule is switched off** |
| `sources` | Required: who raises the alarm, at least one recipient (see below). One match is enough |
| `targets` | Who sees the alarm. Empty = every computer |
| `escalation` | `null` = as *For everyone else*, `[]` = none, or steps `{"minutes": 3, "all": false, "targets": [...]}` (1–1440 minutes, at most 10) |
| `fallback`, `fallback_targets` | If none of the recipients is online: `null` = as *For everyone else*, `"off"`, `"all"` or `"targets"` with `fallback_targets` |
| `title`, `message` | `null` = texts of *For everyone else*. Placeholders `{user}` `{computer}` |
| `folder` | Optional: folder, levels separated by `/`, at most 3 (see [Folders](#folders)) |
| `tags`, `id` | Optional |

**Rule for monitoring events**

| Field | Meaning |
|---|---|
| `name` | Optional, at most 60 characters. Left out in an update, the name stays (from 0.14 on) |
| `source` | Optional: name of the one source the rule is for, case-insensitive. It must exist before the import. Empty = all sources (from 0.14 on) |
| `pattern` | Required. `*` and `?`, case-insensitive, compared with `host/service`, the key and the title; must match the whole text |
| `title`, `message` | `title` required. Placeholders `{host}` `{service}` `{title}` `{message}` |
| `severity` | `""` = as reported, `"error"`, `"warning"`, `"info"` |
| `targets` | Who sees the message. Empty = every computer |
| `enabled` | `true` or `false`. Left out, the rule is **switched on** (files before 0.12.0) |
| `folder` | Optional: folder, as for the silent alarm |
| `tags`, `id` | Optional |

**Recipients** are written `kind:value`, as everywhere in Notiflag (see [Recipients](recipients.md)):
`host:PC-FIN-*`, `user:anna`, `group:CN=HR,OU=Groups,DC=corp,DC=local`, `ou:OU=Sales,DC=corp,DC=local`,
`team:Reception`, `entra-group:<object ID>`, `entra-user:<object ID>`. Notification groups must exist before the import.

## AI template

Next to **Import…**, **AI template** downloads a ZIP for the kind of rules. With it you let an AI assistant prepare an
import file, for example from a list of your groups from Entra ID:

- `prompt.md`: the text for the AI. It explains the format, that the first rule that fits from the top applies, and
  how to write sources and recipients. It tells the AI to ask when an assignment is unclear instead of inventing
  groups. Filled in are the kinds of recipients switched on on your server and the names of your notification groups,
  for monitoring rules also those of your sources (from 0.14 on).
  You paste your documents at the bottom.
- the JSON schema of the kind of rules, the same as under [File format](#file-format)
- `example.json`: a few typical rules
- `README.md`: the steps and a note on data protection

The texts are German when the UI is German, otherwise English.

**Data protection:** only pass on group names and object IDs, no lists of users or members, and only to an AI service
that your company has approved for this. From your Notiflag, the template only contains the names of the notification
groups, for monitoring rules also those of the sources (from 0.14 on), and which kinds of recipients are switched on.

Open the AI's file with **Import…**. The preview checks every rule; nothing is stored before **Apply**.

The schema in the template and in `docs/schemas` is built by the server from the same limits it checks an import with.
A test makes sure both agree.

## Prompt templates for AI assistants

For tasks the AI template does not cover (analysing errors, tidying existing rules), here are more templates.

Copy a template, replace the parts in `<…>` and paste your data below it. Check the result with the import preview: it
finds every formal error before anything is stored. Whether a rule does what you mean, only you can judge; for the silent
alarm, test afterwards with **Which rule applies?**.

Remove or pseudonymise personal data before you paste it, if the AI service is not approved for it. Group object IDs and
group names are usually enough.

### Prepare rules of the silent alarm from a group list

```text
You prepare an import file for "Notiflag", a status bar for Windows desktops with a silent alarm.
The file format is described by this JSON schema:
https://raw.githubusercontent.com/GerryCrooked/notiflag/main/docs/schemas/notiflag-alarm-rules.v1.schema.json

Rules:
- Rules are tried from top to bottom; the first switched-on rule whose "sources" fit the person raising the
  alarm applies. Put specific rules before general ones.
- Recipients are "kind:value": entra-group:<object ID>, entra-user:<object ID>, group:<AD DN>, ou:<AD DN>,
  user:<sAMAccountName>, team:<notification group>, host:<computer pattern>. Use only kinds and values that appear in
  my data or my list of notification groups. Never invent object IDs.
- Prefer user groups as "sources"; computer names do not work on terminal servers.
- Set "enabled": true, "escalation": null, "fallback": null, "title": null, "message": null unless I ask otherwise.
- Every rule gets the keyword "<keyword, e.g. import-2026-12-15>" in "tags".
- Rule names: unique, at most 60 characters, readable (e.g. "HR to management").
- Output only the JSON object {"format":"notiflag-alarm-rules","version":1,"rules":[…]} and nothing else.
  After it, list in plain text every line of my data you could not turn into a rule, and why.

What I want: <e.g. an alarm from each department goes to its team leads and to reception; the works council only to
the works council chair>.

My notification groups: <e.g. Reception, Management, IT on call>

My groups (CSV with object ID and display name):
<paste here>
```

A group list from Entra ID can be exported in the Microsoft Entra admin center (**Groups → All groups → Download groups**)
or with Microsoft Graph PowerShell:

```powershell
Get-MgGroup -All -Property Id,DisplayName,SecurityEnabled,GroupTypes |
  Select-Object Id, DisplayName, SecurityEnabled, @{n='GroupTypes'; e={$_.GroupTypes -join ';'}} |
  Export-Csv groups.csv -NoTypeInformation -Encoding UTF8
```

### Prepare monitoring rules from alert texts

```text
You prepare an import file for "Notiflag". Notiflag turns technical monitoring alerts into messages users understand.
The file format is described by this JSON schema:
https://raw.githubusercontent.com/GerryCrooked/notiflag/main/docs/schemas/notiflag-monitoring-rules.v2.schema.json

Rules:
- "pattern" uses * (any text, also across "/") and ? (one character), case-insensitive, and must match the WHOLE
  text. It is compared with "host/service", the alert key and the alert title. Example: "mail*/*" matches every
  alert of hosts starting with "mail".
- Rules are tried from top to bottom; the first match wins. Specific patterns first.
- "source" limits a rule to one source, by its name. Leave it out for all sources. Use only sources I name.
- "title" and "message" are for users without IT knowledge: what does not work, what they should do, in <language>.
  Placeholders: {host} {service} {title} {message}. Keep titles under 120 characters.
- "severity": "error" for outages, "warning" for degradations, "info" for notices, "" to keep what the monitoring says.
- "targets": [] means every computer. Use only recipients I name.
- Every rule gets the keyword "<keyword>" in "tags".
- Output only {"format":"notiflag-monitoring-rules","version":2,"rules":[…]}, then in plain text which alerts you
  left out and why.

My monitoring system: <e.g. Zabbix, Checkmk, PRTG>
Alerts that should reach users (host, service, typical alert text):
<paste here>
```

### Find out why an import failed

```text
Notiflag refused my rule import. The file format is described by this JSON schema:
<schema link from above for the kind of rules>

Below are the problems Notiflag reported (the rule number counts from 1 in the file) and the file itself.
For each problem: explain the cause in one sentence and show the corrected rule. Do not change rules without a
problem. At the end, output the complete corrected file as JSON.

Facts about my server: AD connected: <yes/no>. Entra ID connected: <yes/no>.
Existing notification groups: <names>.

Problems:
<paste the problem list of the import preview>

File:
<paste the file>
```

### Review existing rules

```text
Here is an export of my Notiflag rules (<silent alarm / monitoring>). Format:
<schema link from above for the kind of rules>

Rules are tried from top to bottom; the first switched-on rule that fits applies. Please check and report, without
changing the file:
1. Rules that can never apply because an earlier rule always fits first.
2. Rules that do the same, or nearly the same.
3. Silent alarm: confidential alarms (for example for HR or the works council) whose "fallback" is null or "all",
   so that they may reach every computer when no recipient is online.
4. Monitoring: patterns that probably match more than intended (for example "*" or "*a*").
5. Texts users may not understand.
Order the findings by risk. Then propose a corrected order.

Export:
<paste the file>
```

## API

The same is available for scripts, see [API](api.md#rules).
