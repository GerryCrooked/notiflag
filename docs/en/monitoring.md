---
id: monitoring
title: Connect your monitoring
seo_title: Connect monitoring: Zabbix, Checkmk, PRTG & webhooks
description: Connect monitoring, RMM, ticket systems and Microsoft 365 to Notiflag – sources, rules, delay, keys and troubleshooting.
lang: en
slug: monitoring
order: 11
---

# Connect your monitoring

A problem in your monitoring opens a message, the recovery resolves it. In between, rules decide in which words and
for whom – and everything without a rule waits for a one-click approval.

## Supported systems

The step-by-step guides per system are in the repository.

| System | Guide | How | Tested with |
|---|---|---|---|
| Zabbix 6.0+ | [zabbix](https://github.com/GerryCrooked/notiflag/blob/main/integrations/zabbix/README.md) | Media type (YAML import) | Zabbix 7.0 |
| Checkmk 2.0+ | [checkmk](https://github.com/GerryCrooked/notiflag/blob/main/integrations/checkmk/README.md) | Notification script | Checkmk 2.4 |
| PRTG | [prtg](https://github.com/GerryCrooked/notiflag/blob/main/integrations/prtg/README.md) | PowerShell script or HTTP action | PowerShell 7, without PRTG |
| Nagios, Naemon, Icinga | [nagios-icinga](https://github.com/GerryCrooked/notiflag/blob/main/integrations/nagios-icinga/README.md) | Shell script + commands | Nagios 4.5, Icinga 2.14 |
| Prometheus Alertmanager | [alertmanager](https://github.com/GerryCrooked/notiflag/blob/main/integrations/alertmanager/README.md) | `webhook_configs` | Alertmanager 0.28 |
| Grafana | [grafana](https://github.com/GerryCrooked/notiflag/blob/main/integrations/grafana/README.md) | Contact point *Webhook* | Grafana 13 |
| Uptime Kuma | [uptime-kuma](https://github.com/GerryCrooked/notiflag/blob/main/integrations/uptime-kuma/README.md) | Notification *Webhook* | Uptime Kuma 1.23 |
| LibreNMS | [librenms](https://github.com/GerryCrooked/notiflag/blob/main/integrations/librenms/README.md) | Alert transport *API* | LibreNMS 26.11 |
| Microsoft 365 service health *(in development)* | [microsoft-365](https://github.com/GerryCrooked/notiflag/blob/main/integrations/microsoft-365/README.md) | App registration + 3 lines in `.env`; the server polls | stand-in for Graph |
| Azure Monitor | [azure-monitor](https://github.com/GerryCrooked/notiflag/blob/main/integrations/azure-monitor/README.md) | Action group *Webhook* | vendor docs only |
| Power Automate (alert e-mails …) | [power-automate](https://github.com/GerryCrooked/notiflag/blob/main/integrations/power-automate/README.md) | Flow with HTTP action | vendor docs only |
| NinjaOne *(in development)* | [ninjaone](https://github.com/GerryCrooked/notiflag/blob/main/integrations/ninjaone/README.md) | Notification channel *Webhook* | vendor docs only |
| Atera *(in development)* | [atera](https://github.com/GerryCrooked/notiflag/blob/main/integrations/atera/README.md) | Poller script at the service provider | stand-in for the API |
| Datto RMM | [datto-rmm](https://github.com/GerryCrooked/notiflag/blob/main/integrations/datto-rmm/README.md) | Monitor webhook | vendor docs only |
| N-able N-central | [n-able](https://github.com/GerryCrooked/notiflag/blob/main/integrations/n-able/README.md) | HTTP-XML notification | vendor docs only |
| Tactical RMM | [tactical-rmm](https://github.com/GerryCrooked/notiflag/blob/main/integrations/tactical-rmm/README.md) | Webhook in alert template | vendor docs only |
| ConnectWise, Kaseya VSA, N-sight … | [other-rmm](https://github.com/GerryCrooked/notiflag/blob/main/integrations/other-rmm/README.md) | Alert e-mails or script | – |
| Zammad | [zammad](https://github.com/GerryCrooked/notiflag/blob/main/integrations/zammad/README.md) | Webhooks + triggers | Zammad 7.2 |
| GLPI | [glpi](https://github.com/GerryCrooked/notiflag/blob/main/integrations/glpi/README.md) | Webhooks with filter | GLPI 12 |
| Znuny / OTRS | [znuny-otrs](https://github.com/GerryCrooked/notiflag/blob/main/integrations/znuny-otrs/README.md) | Generic Agent module | Znuny 6.5 |
| Jira Service Management | [jira-service-management](https://github.com/GerryCrooked/notiflag/blob/main/integrations/jira-service-management/README.md) | Automation rules | vendor docs only |
| ServiceNow | [servicenow](https://github.com/GerryCrooked/notiflag/blob/main/integrations/servicenow/README.md) | Business rule | mocked objects |
| TOPdesk | [topdesk](https://github.com/GerryCrooked/notiflag/blob/main/integrations/topdesk/README.md) | Action Management | vendor docs only |
| curl, scripts, backup jobs | [curl](https://github.com/GerryCrooked/notiflag/blob/main/integrations/curl/README.md) | `curl` or `notiflag-notify.sh` | bash, dash, busybox |

"Tested with" means: a problem and its recovery were sent from the real system to a test server, and the message
appeared and was resolved. "Vendor docs only" means the payloads follow the vendor's documentation and were tested
against Notiflag, but not sent by the product itself. Systems without a guide use the [generic
format](#generic-format).

## Vendor documentation

Where the vendor explains how to set up the webhook, script or channel in each system.

| System | Vendor docs |
|---|---|
| Zabbix | [Webhook media type](https://www.zabbix.com/documentation/7.0/en/manual/config/notifications/media/webhook), [Import media types](https://www.zabbix.com/documentation/7.0/en/manual/xml_export_import/media), [Action operations](https://www.zabbix.com/documentation/7.0/en/manual/config/notifications/action/operation) |
| Checkmk | [Notification scripts](https://docs.checkmk.com/2.4.0/en/notifications.html#scripts), [Notification rules](https://docs.checkmk.com/2.4.0/en/notifications.html) |
| PRTG | [Notification templates](https://www.paessler.com/manuals/prtg/notification_templates), [Notification triggers](https://www.paessler.com/manuals/prtg/notification_triggers_settings), [Custom notifications](https://www.paessler.com/manuals/prtg/custom_notifications) |
| Nagios, Naemon, Icinga | [Nagios: notifications](https://assets.nagios.com/downloads/nagioscore/docs/nagioscore/4/en/notifications.html), [Nagios: command objects](https://assets.nagios.com/downloads/nagioscore/docs/nagioscore/4/en/objectdefinitions.html#command), [Icinga 2: notifications](https://icinga.com/docs/icinga-2/latest/doc/03-monitoring-basics/#notifications), [Naemon: notifications](https://www.naemon.io/documentation/usersguide/notifications.html) |
| Prometheus Alertmanager | [webhook_config](https://prometheus.io/docs/alerting/0.28/configuration/#webhook_config), [Alerting rules](https://prometheus.io/docs/prometheus/latest/configuration/alerting_rules/) |
| Grafana | [Webhook contact point](https://archive.grafana.com/docs/grafana/v13.0/alerting/configure-notifications/manage-contact-points/integrations/webhook-notifier/), [File provisioning](https://grafana.com/docs/grafana/latest/alerting/set-up/provision-alerting-resources/file-provisioning/), [Notification policies](https://grafana.com/docs/grafana/latest/alerting/configure-notifications/create-notification-policy/) |
| Uptime Kuma | [Webhook provider (source)](https://github.com/louislam/uptime-kuma/blob/1.23.16/server/notification-providers/webhook.js) |
| LibreNMS | [API transport](https://docs.librenms.org/Alerting/Transports/Api/), [Alert templates](https://docs.librenms.org/Alerting/Templates/) |
| Microsoft 365 | [Service communications API](https://learn.microsoft.com/en-us/graph/api/resources/service-communications-api-overview?view=graph-rest-1.0), [List issues](https://learn.microsoft.com/en-us/graph/api/serviceannouncement-list-issues?view=graph-rest-1.0), [Register an app](https://learn.microsoft.com/en-us/entra/identity-platform/quickstart-register-app) |
| Azure Monitor | [Action groups](https://learn.microsoft.com/en-us/azure/azure-monitor/alerts/action-groups), [Common alert schema](https://learn.microsoft.com/en-us/azure/azure-monitor/alerts/alerts-common-schema), [Service Health alerts](https://learn.microsoft.com/en-us/azure/service-health/alerts-activity-log-service-notifications-portal), [Resource Health alerts](https://learn.microsoft.com/en-us/azure/service-health/resource-health-alert-monitor-guide) |
| Power Automate | [E-mail triggers](https://learn.microsoft.com/en-us/power-automate/email-triggers), [HTTP action](https://learn.microsoft.com/en-us/azure/connectors/connectors-native-http) |
| NinjaOne | [Notification channels](https://www.ninjaone.com/docs/getting-started/alerting-and-notifications/endpoint-notification-channels-alerts/), [API webhook](https://app.ninjaone.com/apidocs-beta/core-resources/operations/configureWebhook) |
| Atera | [Using the Atera API](https://support.atera.com/hc/en-us/articles/219083397-Using-the-Atera-API) |
| Datto RMM | [Monitor webhooks](https://rmm.datto.com/help/en/Content/3NEWUI/Monitors/Webhooks.htm) |
| N-able N-central | [User notification methods](https://documentation.n-able.com/N-central/userguide/Content/User_Management/Role%20Based%20Permissions/user_notification_methods.htm), [XML notifications schema](https://developer.n-able.com/n-central/docs/xml-notifications-schema) |
| Tactical RMM | [Web hooks](https://docs.tacticalrmm.com/functions/webhooks/), [Alerting](https://docs.tacticalrmm.com/functions/alerting/) |
| Kaseya VSA 9, N-sight | [Kaseya VSA 9: alerts](https://help.vsa9.kaseya.com/help/Content/VSA/4239.htm), [N-sight: server alerts](https://documentation.n-able.com/remote-management/userguide/Content/selectemailsforspecificchecksorwhereaserverisoverdue.htm), [N-sight: mail templates](https://documentation.n-able.com/remote-management/userguide/Content/setupthemailtemplates.htm) |
| Zammad | [Add webhooks](https://admin-docs.zammad.org/en/latest/manage/webhook/add.html), [Trigger](https://admin-docs.zammad.org/en/latest/manage/trigger.html) |
| GLPI | [Webhook](https://help.glpi-project.org/documentation/modules/configuration/webhook) |
| Znuny / OTRS | [Znuny: Generic Agent](https://doc.znuny.org/znuny/admin/automation/generic_agent/index.html), [OTRS: Generic Agent](https://academy.otrs.com/doc/admin/processes-automation/generic-agent/) |
| Jira Service Management | [Send web request](https://support.atlassian.com/cloud-automation/docs/jira-automation-actions/#Send-web-request) |
| ServiceNow | [Business rules](https://www.servicenow.com/docs/r/zurich/api-reference/business-rules-classic/c_BusinessRules.html) |
| TOPdesk | [Creating actions](https://docs.topdesk.com/en/creating-actions.html), [Action sequences](https://docs.topdesk.com/en/composing-your-action-sequence.html) |
| curl | [curl man page](https://curl.se/docs/manpage.html), [HTTP POST with curl](https://everything.curl.dev/http/post/index.html) |

Links checked: December 8, 2026. Gaps: Uptime Kuma has no page about its webhook (the link goes to the source code). The
ConnectWise documentation and Atera's API reference require a login. Atera retires legacy API keys on January 26, 2027;
see the Atera guide.

## How it works

```text
 monitoring ──POST──► /api/hooks/<token> ──► event (key, problem/recovery, host, service, title, text, severity)
                                                   │
        problem ──► already open for this key? ── yes ──► "duplicate" (nothing changes)
           │ no
           ├─ a rule matches ─────────────► message in the rule's words        "created"
           └─ no rule: source's setting ──► Hold for approval                 "draft"
                                             Publish as received               "created"
                                             Ignore                            "ignored"
        recovery ─► open message for this key? ─► published: green "Resolved" "resolved"
                                                   draft or still in the delay: deleted silently  "cancelled"
                                                   none: nothing                "ignored"
```

- **One source per monitoring system** (or per instance). Keys are only compared within one source.
- **A rule is for all sources or for exactly one** (from 0.14 on). They are tried from top to bottom; the first match wins.
- **Delay**: a published message only appears after this time. If the recovery comes first, it is deleted and nobody
  saw it.
- **Recipients**: a rule's recipients win; without a rule those of the source apply. Empty =
  everyone.

## Connect a source

**Monitoring** lists every source with its last event and what happens without a matching rule. **Connect a source** takes
you through three steps:

1. **What do you connect?** The **system** helps with the name and leads to its guide; it is not stored. The **name**, e.g.
   `Zabbix`, appears as the origin in the history.
2. **Enter the address**: after **Create**, Notiflag shows the webhook URL and a ready `curl` test command:
   `https://status.example.com/api/hooks/sb_0123456789abcdef…`. **Copy it now** – only a hash of the token is stored. Lost
   it? [Create a new address](#new-address). Once the first event has arrived, it says so here.
3. **What if no rule fits?**
   - **Alerts without a matching rule**: start with **Hold for approval**. Such alerts wait under
     *Messages → Needs you* until someone clicks *Publish* or *Discard*.
   - **Recipients**: who gets alerts without a matching rule; empty for everyone.
   - **Wait before showing (seconds)**: applies with a rule, too. `60` is a good value against short blips, `0` while
     testing.

Name, behaviour, recipients and delay can be changed later with **Connection** at the source. The change applies to new alerts.
The Microsoft 365 source is found by its name: when renaming it, change `M365_INTEGRATION` too. **Delete** is there as
well: alerts of the source are refused from then on, and you end its open messages by hand.
Rules for this source only [stay, but no longer apply](#rules-for-one-source).

From 0.14 on the source shows how many rules are for it only and how many are for all sources. **Rules** opens the
[rules](#rules), filtered to these two. **New rule** then starts with the source and a folder with its name.

Treat the URL like a password: whoever has it can put messages on every screen. *Last event* is the quickest way to see
whether anything arrives at all.

### New address

From 0.14 on. If the address is lost or known to others, create a new one with **Connection → Create a new address**. The old
one stops working at once: until you enter the new one in the monitoring system, no alerts arrive. Rules and settings
stay. The server asks Microsoft 365 itself, so the button is missing there.

### Export and import sources

From 0.14 on, under **Monitoring → Import and export**. The file holds name, behaviour without a rule, delay and recipients,
but **never the address**, nor a hash of it.

- Before anything is stored, a preview shows what is new, what changes and where there are problems. With a problem, e.g. an
  unknown notification group, nothing is stored.
- Sources with the same name: **Skip**, or **Take over the settings**; their old address stays valid.
- Every new source gets a new address. All of them are shown together once, with **Copy**.

Import the sources before the [rules](rules-import-export.md): a rule for one source finds it by its name.

```json
{"format":"notiflag-sources","version":1,"sources":[
  {"name":"Zabbix","unmatched":"draft","delay_seconds":60,"targets":["team:IT"]}]}
```

`unmatched` is `draft`, `publish` or `ignore`. `targets` is required for new sources; an empty list means everyone.

## Problem and recovery

Notiflag only acts on problems and recoveries. Acknowledgements, downtimes, flapping, comments and test
notifications without a state are ignored.

| Value (case-insensitive) | Meaning |
|---|---|
| `problem` `down` `critical` `crit` `warning` `warn` `unknown` `unreachable` `firing` `error` `fail` `failed` `failure` `alerting` `1` | **problem**: open a message |
| `ok` `up` `resolved` `recovery` `recovered` `resolve` `normal` `0` | **recovery**: resolve the message |
| anything else (`ACKNOWLEDGEMENT`, `pending`, …) | ignored |

**Severity** – decides the colour:

| Notiflag | Words that map to it |
|---|---|
| Outage | `error` `critical` `crit` `highest` `high` `disaster` `major` `page` `down` `unreachable` `unknown` |
| Degraded | `warning` `warn` `average` `minor` `moderate` `medium` `degraded` |
| Notice | `info` `information` `informational` `not classified` `none` `notice` `low` `lowest` |

Without one, a `warning` state becomes Degraded and every other problem Outage. A rule can override it.

## The key

Every event has a **key**. The recovery must carry the same key as the problem, otherwise the message stays. The
guides set it appropriately (e.g. `zabbix-<event id>`, `host/service` for Checkmk and Nagios, the fingerprint for
Alertmanager and Grafana).

While a message for a key is open (published, in its delay or waiting for approval), further problems with that key are
answered with `duplicate` – repeats, escalations and a change from *Warning* to *Critical* do not create a second
message. After it is resolved or discarded, the key is free again.

## Rules

Users should read "E-mail is disrupted. We are working on it." rather than `SMTP CRITICAL - connect to port 25 failed`.
That is what rules are for. **Rules → Monitoring → New rule**. The list is on the left, the chosen rule on the right,
read from left to right: *When this comes in* → *Show this* → *To these people*.

| Field | Meaning |
|---|---|
| **Name of the rule** | Optional, from 0.14 on. Shown in the list; without a name the list shows the title. Names may occur twice |
| **Source** | From 0.14 on: **All sources** or exactly one, see [Rules for one source](#rules-for-one-source) |
| **Host/service** | Pattern with `*` (any text) and `?` (one character), case-insensitive. Compared with `host/service`, the key and the title; any of the three may match. The pattern must match the **whole** text: `mail01` does not match `mail01/SMTP`, `mail01/*` does. `*` also spans `/` |
| **Title** / **Message** | What users read. Placeholders: `{host}` `{service}` `{title}` `{message}` |
| **Severity** | *As reported* keeps the alert's severity |
| **Recipients** | Who sees it. A new rule has none yet: choose recipients, or **Everyone** on purpose; without them it cannot be saved |
| **Folder** | Optional, only sorts the list, see [Folders](rules-import-export.md#folders) |
| **Keywords** | Optional, to find rules again: filter the list with `tag:keyword` |
| **Active** | Switched off, the rule stays in the list but does not apply |

Rules are tried from top to bottom: the first that fits wins. Change the order with **↑ Up**
and **↓ Down** at the chosen rule. To change a rule, click it and save at the bottom; with changes not saved yet,
Notiflag asks before it opens the next one. For whatever fits no rule, the setting of the source applies (last row
of the list, **Everything else**). From 0.11.0 there can be up to 5000 rules, and they can be
[exported and imported as JSON](rules-import-export.md), for example prepared with an AI assistant. A rule behind a
wider pattern is marked [*Never applies*](rules-import-export.md#rules-that-never-apply).

A message created by a rule is published **without approval** (after the delay). The usual set-up: rules for the
alerts you have thought about, *Hold for approval* for everything else.

Below the pattern you see how many of the latest events in the [inbound log](#inbound-log) the rule would have fitted,
and how many of them a rule further up takes first. It compares with up to 1000 problems, exactly the way Notiflag
decides when it counts. For a rule for one source, only the events of that source count.

### Rules for one source

From 0.14 on a rule is for **All sources** or for exactly one. Rules from before the update stay for all of them.

- **Source** above the list shows what can apply to a source: its own rules and those for all sources.
- Source and folder are separate: the source decides what the rule is for. The folder only sorts.
- **If you delete a source**, its own rules stay, are marked *Source missing* and do not apply. They never become rules for
  all sources by themselves. Choose another source at the rule, and it applies again.

A version before 0.14 does not know the source: if you go back to one, all rules are for all sources there.

### Make a rule from it

From 0.12. **Make a rule from it** turns an entry of the inbound log, or a message waiting for approval, into a rule.
The form is filled in: source, pattern, title and severity from the alert, `{message}` as the message. For the pattern you
choose:

| Choice | Pattern | fits |
|---|---|---|
| Exactly this service on this host | `mail01/SMTP` | only this alert |
| All services of this host | `mail01/*` | everything from `mail01` |
| This service on all hosts | `*/SMTP` | SMTP on every host |
| Events with this title | `SMTP not responding` | every alert with this title, from any host |

For the two wider patterns Notiflag proposes `{title}` as the title, so that every alert keeps its own. A title you
wrote yourself stays when you change the choice. Nothing is saved until you have chosen recipients and click **Create**; new rules go to the end
of the list. If an alert has neither host nor service, the title is the only choice; without a title either, the key
becomes the pattern.

### Which rule applies?

From 0.12. Below the chosen rule, enter source, host and service, if needed title, message and severity as well,
and click **Check**.
Notiflag shows which rule would apply (or what the source does without a fitting rule), who would get the message,
how the bar would read with the placeholders filled in, the waiting time and the steps of the decision. **Which rule
applies?** on an entry of the [inbound log](#inbound-log) takes an event as it came in, with its source.

Nothing is stored or sent. The trial uses the same evaluation as a real alert. If a message for the alert is open right
now, that comes first: a real alert would then only count as a repeat. What the rules decide applies only once that
message is resolved.

Examples:

| Pattern | Title | Message | Matches |
|---|---|---|---|
| `mail*/*` | E-mail is disrupted | Sending and receiving e-mail may not work. We are working on it. | every alert of hosts `mail…` |
| `*/SMTP*` | E-mail is disrupted | Outgoing e-mail is delayed. | the SMTP service on any host |
| `erp-db?/*` | The ERP system is unavailable | Please save your work. We will tell you when it is back. | `erp-db1/…` to `erp-db9/…` |
| `*vpn*` | VPN connections are failing | Working from home is currently not possible. | anything with "vpn" in host, service, key or title |

## Ticket systems: known outages for everyone

Monitoring reports what it detects. A ticket system covers the rest: when IT knows about an outage – reported by
users, by a supplier, found by an engineer – the ticket for it puts the message on every desk. Users see "IT is on it"
and do not open twenty more tickets. When the ticket is solved, the message is resolved.

- **Only marked tickets**: a tag, a category, a queue, the highest priority or the system's major-incident flag.
- **Ticket number = key.** Opening or marking sends a problem, solving/closing the recovery.
- **Hold for approval** is recommended: ticket titles are written for IT, not for users.

Guides for Zammad, GLPI, Znuny/OTRS, Jira Service Management, ServiceNow and TOPdesk are in the table above. Other
systems (helpLine, Freshservice, HaloPSA, Autotask, …): an outgoing webhook, an HTTP step in automations or a script
action sends the generic format with `"key": "<system>-<ticket number>"`.

## Generic format

For systems without a guide: `POST` to the webhook URL, a JSON object (or an array of up to 200). The `Content-Type`
is not checked; flat XML is accepted as well (for N-able N-central).

```json
{
  "status":   "problem",
  "host":     "mail01",
  "service":  "SMTP",
  "message":  "Port 25 does not answer",
  "severity": "error",
  "key":      "optional-stable-id",
  "title":    "optional, default: \"SMTP (mail01)\""
}
```

| Field | Also accepted | Notes |
|---|---|---|
| `status` | `state`, `type` | Required, see [Problem and recovery](#problem-and-recovery) |
| `host` | `hostname`, `instance` | One of host, service, key, title is required |
| `service` | `check`, `trigger` | |
| `key` | `id`, `event_id` | Recommended; default `host/service` |
| `title` | `summary`, `subject`, `name` | Default `service (host)`; at most 120 characters |
| `message` | `description`, `output`, `text`, `msg` | At most 1500 characters |
| `severity` | `priority` | see severity |

Answer: `{"ok": true, "events": ["created"]}` – per recognised event one of `created`, `draft`, `duplicate`,
`resolved`, `cancelled`, `ignored`. An empty list means: neither a problem nor a recovery was recognised.

**Authentication** – three equivalent ways:

| Way | Call | When |
|---|---|---|
| Token in the path | `POST /api/hooks/<token>` | everything that only takes a URL |
| Bearer header | `POST /api/hooks` with `Authorization: Bearer <token>` | keeps the token out of URLs and logs |
| Query parameter | `POST /api/hooks?token=<token>` | tools that can neither change the path nor set headers |

## Inbound log

From 0.12. Under **Monitoring → Inbound log** you see what the sources sent and what became of it. New
entries appear within a few seconds, without reloading the page. This helps most when an alert was dropped because no
rule fitted: such entries are marked red.

The table shows time, source, alert, what Notiflag did, and the rule. A click on the rule opens it, **Create a rule** makes
one from the alert. Click the alert to see how it was decided
(which rule fitted, or that none did, which setting of the source applied, the waiting time) and the received
data. **Show rule …** takes you to the rule, [**Make a rule from it**](#make-a-rule-from-it) creates one, [**Which rule applies?**](#which-rule-applies) tries the
event against the current rules.

| Result | Meaning |
|---|---|
| Rule applied, published | The first matching rule sets text, severity and recipients |
| No rule, published as received | Setting *Publish as received* |
| No rule, held for approval | Setting *Hold for approval*: the message waits under **Messages** |
| No rule, dropped | Setting *Ignore*: nothing was shown |
| Recovered before it was shown | The recovery came within the waiting time or before approval |
| Repeat of an open message | A message for this key is already open |
| OK again, message resolved | The recovery ended the open message |
| OK again, no open message | Nothing was open that could have ended |
| Refused | Invalid token or data not readable |
| Nothing recognised | Readable data without a problem or recovery, e.g. an acknowledgement |

Filter by source, result and text; **Only dropped** shows the dropped alerts. **Pause** freezes the list, for
example while you read an entry. The same thing again within a minute is counted on its entry ("3 times") instead of
adding a line, so many invalid requests from outside stay one line as well.

**Privacy:** received data can contain names and other personal data. Therefore:

- Entries are deleted after 7 days, and there are at most 5000. Set both under **Keeping entries**; with 0 days
  Notiflag logs nothing any more and, after asking, deletes all entries. **Empty the log** deletes all entries at once.
- Tokens, passwords, `Authorization` values and similar fields are removed before anything is stored; request headers
  are never stored.
- **Monitoring → Import and export → Export as CSV** (from 0.14 on) saves all entries that fit the filters set, as a table for
  Excel, without the received raw data. An apostrophe in front of a value keeps Excel from running it as a formula. The
  file can contain personal data and is not deleted by itself.
- Only admins see the log. It is not transferred to a service provider's hub.
- If logging fails, the alert is processed all the same.

## Troubleshooting

Look at the [inbound log](#inbound-log) first: it says whether something arrived and what became of it.

Quickest from outside: one manual call from the monitoring server itself – it tests network, TLS, token and policy in one go:

```bash
curl -sS -X POST 'https://status.example.com/api/hooks/<token>' -H 'Content-Type: application/json' \
  -d '{"status":"problem","host":"notiflag-test","service":"manual"}'
curl -sS -X POST 'https://status.example.com/api/hooks/<token>' -H 'Content-Type: application/json' \
  -d '{"status":"ok","host":"notiflag-test","service":"manual"}'
```

| Symptom | Cause and fix |
|---|---|
| `401 Unknown integration token` | Token copied incompletely or source deleted |
| `400 JSON body required` | The tool sends form data, or inserts text with quotes unescaped into a JSON template |
| `SSL certificate problem` | The monitoring server does not trust your certificate – install the root CA there, do not switch verification off |
| `{"ok":true,"events":[]}` | Neither problem nor recovery – a test button, an acknowledgement, `pending` or an unknown state word |
| `draft`, but nothing on screen | As designed: *Hold for approval*. Approve it or add a rule |
| `created`, but nothing on screen yet | The delay is running |
| Message does not go away | The recovery never arrived (switched off in the monitoring) or arrived with a different key |
| `ignored` for a recovery | No open message for that key: already resolved, discarded, or sent to another source |
| A discarded alert comes back | The monitoring repeats notifications; after *Discard* the key is free. Stop it at the source |
| Rule does not match | Patterns must match the whole text: `mail01/*` instead of `mail01`, `*/SMTP` instead of `SMTP` |

The server log has one line per event with source, key, problem/recovery and outcome:

```bash
docker compose logs --since 1h notiflag | grep "monitoring event"
```

Full reference: [docs/INTEGRATIONS.md](https://github.com/GerryCrooked/notiflag/blob/main/docs/INTEGRATIONS.md).
