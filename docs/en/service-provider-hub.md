---
id: service-provider
title: For IT service providers
seo_title: Service provider hub: serve many clients centrally
description: Connect customer servers to the Notiflag hub, send messages to one, several or all customers, and what the customer controls.
lang: en
slug: service-provider-hub
order: 12
---

# For IT service providers

IT service providers run a central **hub** and connect their customers' Notiflag servers to it. The hub is a separate,
commercial product; the customer side is part of every Notiflag server.

```text
   Service provider                          Customer
 ┌──────────────────────┐            ┌─────────────────────────────────────┐
 │ Hub                  │  ◄───────  │ Notiflag server                     │
 │  · customer overview │   HTTPS,   │  · own directory, branding,         │
 │  · messages to one,  │  outgoing  │    monitoring, notification groups  │
 │    several or all    │    only    │  · HUB_URL + HUB_TOKEN              │
 │    customers         │            │  · decides: show / approve / off    │
 └──────────────────────┘            └──────────────────┬──────────────────┘
                                                        │
                                               customer's desktops
```

Every customer keeps a complete server of their own; it keeps working when the hub is unreachable.

## What the hub does

- **Customers**: create a customer, hand over two lines (`HUB_URL`, `HUB_TOKEN`). The customer server connects
  outbound – nothing has to be opened at the customer, no VPN, no port forwarding.
- **Overview** per customer: online, or offline since when, server version, computers with client version and last
  contact, active messages, shared notification groups; plus the total of computers across all customers (last 30 days).
- **Messages to customers**: choose the recipient *Customer*, then the customer or *All customers*, then *Whole customer*
  or one of the notification groups the customer has shared. If the customer is offline, the hub says how old the list of
  groups is. Per message the provider sees whether it is shown at the customer, waiting for approval, resolved or
  discarded – and by whom – or that the group is not shared.
- **Patterns** can be typed into the customer field and used through the API: `Practice*` for all customers whose name
  starts like that, `*/Accounting` for that group at every customer, `Name/group` for one group of one customer.
- **Nothing is sent by accident**: in the hub, every message, rule and integration needs a chosen recipient. *Only
  computers directly on this hub* means the provider's own desktops, not those of the customers.
- **Central monitoring**: integrations and rules work in the hub like in any server; with recipient *Customer* a
  central monitoring feeds the customers' bars.
- **Silent alarms** of customers are visible to the provider with title and time and can be ended there.

The hub is itself a complete Notiflag server (with its own desktops, if wanted) and, like it, runs with Docker behind
an HTTPS reverse proxy. Image and hub license are available through [notiflag.de](https://notiflag.de/en/).

## Connect a customer

**At the service provider**, in the hub under **Customers → Add customer**: the customer's name, **Create**. The hub
shows the two lines for the customer once.

**At the customer**, in the Notiflag server's `.env`:

```dotenv
HUB_URL=https://hub.example-provider.com
HUB_TOKEN=sbh_…
```

```bash
docker compose up -d
```

Always set both lines. If one is missing, the server does not start and the log says which.

*Settings* at the customer shows whether the connection is up and when the hub was last reached; the hub lists the
customer as *Online*. The customer server must reach `https://<hub>/api/hub/sync`.

To remove a customer: *Delete* in the hub. Its server can then no longer connect.

## What the customer controls

*Settings → General → Messages from your service provider*:

| Setting | Effect |
|---|---|
| *Show right away* (default) | Messages from the hub appear immediately |
| *Hold for approval* | They wait under *Waiting for approval* until a local admin publishes them |
| *Do not accept* | They are ignored |

A local admin can resolve a hub message at any time; it then stays resolved at the customer. A waiting message can be
discarded; it does not come back. Every hub message is marked as published by the service provider.

### Share groups with the provider

The provider can address everyone at the customer, or a **notification group** the customer has shared: *Computers →
Groups*, edit the group, **Share with the service provider**. The switch only appears while a hub is connected. *Messages
from your service provider* shows which groups the provider sees.

- New groups are **not** shared; their names do not leave the server.
- A message to a group that is not shared is shown to nobody. The provider sees that at the message, but not whether the
  group exists. If the message goes to several groups, the shared ones get it.
- Withdrawing a group applies to new messages. A running one stays visible until it is resolved. When a group is shared,
  a message to it that is still active at the provider appears.
- **Updating from 0.9 or older:** if a hub was connected at the first start of 0.10, all existing groups stay shared,
  because the provider could address them until then. Check them once afterwards. Without a hub, none is shared.

Who belongs to a group is decided by the customer; the hub only knows its name. The group may contain Entra groups: the customer creates it
once, the provider addresses it as `Customer/Group`, without access to the customer's tenant.

For its own desktops, the provider connects the hub to [Entra ID](entra-id.md) like any server, with its own tenant. Entra
groups and users can then be chosen in the hub too, for messages, rules and integrations.

## What is sent to the hub

- version and name of the server
- computers that ran the client in the last 30 days: computer name, client version, last contact
- title, severity and kind (manual, monitoring …) of **all** active messages, the customer's own included
- names of the **shared** notification groups, not their members
- the setting for messages from the provider and, for each of the provider's messages, its state at the customer with
  the name of the local admin who approved, resolved or discarded it
- with Entra ID only when the last sync was and whether it is out of date – no groups, members or IDs
- for a silent alarm also its id, its time, whether anybody sees it and who takes care of it (user and computer); its
  title usually contains user and computer name

Not sent: user names other than those listed, names of groups that are not shared, members of groups, message texts,
directory data, settings, tokens.

The hub replaces the group names with every report. Older messages and backups of the hub may still contain earlier names.
A hub before 0.10 shows refused messages only as *delivered*; sharing is enforced all the same.

## License

Customer servers connected to a hub need no license of their own – whatever the number of PCs. The hub needs a hub
license (`LICENSE_KEY` in the hub); its own computers and those of all customers count, see
[How PCs are counted](license.md#how-pcs-are-counted). Partner terms on request through [notiflag.de](https://notiflag.de/en/). See
[License](license.md).

## Protocol

For developers of their own hub the protocol is documented openly:
[docs/HUB.md in the repository](https://github.com/GerryCrooked/notiflag/blob/main/docs/HUB.md#protocol).
