---
id: appearance
title: Appearance and sounds
seo_title: Customize the status bar: appearance and sounds
description: Set the name, colour, logo, language, position and height of the status bar, plus full-screen behaviour, custom labels and sounds.
lang: en
slug: appearance
order: 10
---

# Appearance and sounds

Everything users see and hear is set under **Settings**. After **Save** it applies to all clients immediately – no
redeployment.

## Name, logo and colour

**Settings → Appearance**:

| Setting | Default | Notes |
|---|---|---|
| *Name* | Notiflag | Shown in the web UI (and to the service provider in the hub). At most 70 characters |
| *Subtitle* | standard text of the language | Line below the name in the web UI. At most 140 characters |
| *Colour* | `#1f3a5f` | Colour of the side rail in the web UI |
| *Language* | English | Language of the web UI and of the standard texts on the bar (see below) |
| *Logo* | – | PNG, JPEG or WebP, at most 1 MB. *Remove logo* resets it |

## The bar

**Settings → Bar and sounds**; what is marked with ° stands under *Rarely needed*:

| Setting | Default | Range | Notes |
|---|---|---|---|
| *Position* | Top | Top, Bottom | |
| *Height (px)* | 44 | 24–160 | Normal height, scaled per monitor DPI |
| *Height when new (px)* ° | 88 | height – 300 | A new message first appears taller … |
| *Height when new: for how long (s)* ° | 5 | 0–60 | … and shrinks after this time |
| *Show "Resolved" for (s)* | 90 | 0–3600 | How long the green "Resolved" bar stays |
| *Show on every monitor* | on | | Off = primary monitor only |
| *Stay visible above full-screen windows* ° | on | | See [Windows client](windows-client.md#full-screen-windows-and-remote-desktop) |
| *When a Remote Desktop session fills a monitor* ° | Hide | | Hide, show on top, or (experimental) take out of full screen |
| *Labels in front of the title* ° | standard text of the language | | The label in front of the title per kind. Empty: “Outage”, “Degraded”, “Notice”, “Resolved”, “Silent alarm” in the server language |

The preview under **Messages → Send a message by hand** shows the bar with these settings.

## Server not reachable

Without this setting, clients that lose the server keep showing the last known state – and nothing else;
`server unreachable` only appears in the [client log](windows-client.md#log). Under **Settings → Server not
reachable** you can have them show a message of your own after a while. The page follows what the computer does:
*When to show it?*, *What does the computer check then?*, *Who sees what?*

| Setting | Default | Range | Notes |
|---|---|---|---|
| *Show a message when the server cannot be reached* | off | | Off = everything as before. The fields below are greyed out then |
| *Show it after* | 3 minutes | 1–60 minutes or 2–100 failed connection attempts | The server limits values outside |
| *Kind of message* | Warning | Info, warning, outage | Colour and label as for normal messages |
| *Add target* | no targets | up to 5, each local or external | see [Finding the cause](#finding-the-cause) |
| *Users may hide the message* | on | | See [Laptops and on the road](#laptops-and-on-the-road) |
| *Show nothing when away* | on | | See [Laptops and on the road](#laptops-and-on-the-road) |
| *Show a message for this cause* | on, per cause | | Off = the bar stays as it is for this cause |
| *Title and text per cause* | standard texts, see below | title up to 120, text up to 1500 characters | Empty: standard text in the server language. `{since}` becomes the time (HH:MM) of the first failed attempt |

Under *Who sees what?* you choose a cause; its texts are beside it, the preview of the bar below. The kind of message applies to all
causes alike.

How the client behaves:

- **Minutes** count from the first failed attempt. If the client has not reached the server since it started (restart
  or sign-in while the server is away), they count from the start of the client.
- **The message comes a little later than set.** A running request to the server only gives up after up to 45 seconds;
  only then does the client notice the outage and start counting. With *1 minute* the message therefore appears after
  about 1 to 2 minutes. This goes for minutes and attempts.
- **Attempts** count failed connection attempts. The client waits longer and longer between attempts: 5 s after the
  first failure, 10 s after the second, … at most 60 s. Up to the n-th attempt that is 5 + 10 + … seconds: for 5
  attempts 5 + 10 + 15 + 20 = 50 seconds, for 20 attempts about 14 minutes. When an attempt only fails after waiting
  for an answer (up to 45 s, for example when a firewall drops packets), it takes correspondingly longer. The web
  interface shows the calculation below the field.
- The message is shown **in addition** to the last known messages, first in line. It only exists on that computer and
  is never sent to the server.
- It plays **no sound** – otherwise every computer would beep at once during a network outage. Full screen, Remote
  Desktop and monitors are handled as for any other message.
- The first successful answer from the server removes it at once; from then on the server's state applies again.
- The client keeps the setting in `%LOCALAPPDATA%\Notiflag\offline.json` whenever it changes, together with the look
  of the bar (position, height, labels). That is what makes the message appear after a restart or a new sign-in while
  the server is away. Messages are not kept there: showing an old outage again after a restart could be wrong. When
  the setting is off, the client deletes the file.
- From client 0.13 on. Older clients ignore the setting; a new client with an older server shows nothing.

### Laptops and on the road

From 0.13.1 (server and client). A laptop in flight mode or at home does not reach the server, and still nothing is
broken. To keep the message out of the way then:

- **Show nothing when away:** the client remembers the networks through which it reached the server (address of the
  gateway and DNS suffix, plus the hardware address of the gateway if Windows knows it; for a VPN without a gateway the
  adapter). In any other network – at home without VPN, in a hotel, on a phone hotspot – it shows nothing and does not
  contact the targets either. With a VPN, the VPN counts and not the home network: once the user disconnects it, they
  are simply away.
- It shows **no network** only if a network cable was plugged in at the last contact and the computer is not running on
  battery. Otherwise flight mode or leaving is more likely than an outage. Computers that only use Wi-Fi therefore never
  show "no network". If you want that, switch off *Show nothing when away*.
- **Back in a known network** it asks the server first. Only if that fails does the message appear.
- **Hide:** the message has "× Hide" at its right end. A click takes it away on all monitors until the server answers
  again; the next outage shows it again. Other messages cannot be hidden.

If the server can also be reached from the internet, the client knows the home network after the first contact as well.
When the internet fails there, it does show a message; with local targets it says "Network problem", because it never
reaches those from home. A client that has not reached the server since the change knows no network and shows the message
everywhere.

### Finding the cause

Once the threshold is reached, **each computer looks for the cause from where it stands** and shows the matching
message. If, say, the switch of one department fails, only its computers cannot reach their local targets – only there
does "Network problem" appear; every other computer still reaches the server and shows nothing at all. The server is
not needed for this.

For this you enter up to 5 **targets**, each with a name for the log and the kind **local** (in your own network:
domain controller, file server) or **external** (outside: a DNS server on the internet, a website). Below the targets
stands which causes cannot be recognised with them yet:

- `host:port` for a TCP connection, e.g. `dc01.example.local:445` or `8.8.8.8:443`
- a web address, e.g. `https://notiflag.de`. Any answer counts as reachable, 4xx and 5xx too; only a timeout,
  DNS or connection error counts as not reachable.

Best enter at least one local and one external target. **To recognise a DNS problem, at least one target needs an IP
address instead of a name**, e.g. `8.8.8.8:443` (external) or the IP address of the domain controller (local). Without
one, the client never claims a DNS problem.

Use port 443 for external targets, not 53: many company networks block DNS requests to the outside, and the target would
never be reachable. A local target has to be reachable from every network with clients in it, Wi-Fi included. An
example:

| Name | Target | Kind |
|---|---|---|
| Domain controller | `192.168.1.10:445` | local |
| Google DNS | `8.8.8.8:443` | external |
| Notiflag website | `https://notiflag.de` | external |

No target is set by default. The computers contact the targets only while the server is out of reach; whoever runs an
external target then sees the public IP address of your network, as with any request.

The client goes through the causes in this order; the first that applies wins:

| # | Cause | How the client recognises it | Who sees the message | Standard text |
|---|---|---|---|---|
| 1 | **No network** | Windows has no active network adapter with an IP address (loopback and 169.254.x.x do not count). Always checked, even without targets, and causes no network traffic; the targets are not asked then | everyone | "This computer has no network connection. Please check the cable or Wi-Fi. If that does not help, please contact IT." |
| 2 | **Name resolution (DNS)** | at least one target with an IP address is reachable, and at least one target with a name already fails at name resolution. A name that resolves to a target that does not answer is not a DNS problem | everyone | "Name resolution (DNS) is failing. Some services cannot be reached at the moment." |
| 3 | **Local network** | at least one local target is not reachable | everyone | "There is a network problem in this area. Some systems cannot be reached at the moment." |
| 4 | **Internet** | all local targets are reachable, but **none** of the external ones. If only some of the external targets do not answer, that is no internet problem (clients before 0.13.2: one external target without an answer is enough) | everyone | "The internet connection is disrupted. Internal systems keep working." |
| 5 | **Only the server** | all local targets are reachable and, if there are any, at least one external one | **only** the admin recipients; everyone else sees nothing new | "The network works, but the Notiflag server has not answered since {since}. Please check the server." |
| – | **Unknown** | no targets entered, and Windows has a network | everyone | "The connection to the status server is interrupted. New messages cannot arrive at the moment." |

No standard text says "IT knows about it": a single computer without network is news to IT. Add that to your texts
only if your monitoring really makes sure of it.

The client checks all targets at the same time, 3 seconds each, and repeats this at most every 30 seconds while the
server is away. When the cause changes, the message changes with the next round, and the
[client log](windows-client.md#log) gets one line with the cause and the result of each target, e.g.
`cause: internet (DC (local): reachable, Web (external): not reachable)`. When the server is back, the messages disappear
at once. Until the first check is done (a little over 3 seconds), the client shows nothing yet.

When the network comes back, the targets often answer before the client asks the server again: after each failed
attempt it waits longer, up to 60 seconds. So it asks the server **at once** as soon as a network cause (no network,
DNS, local network, internet) goes away or only the server is left; the log then says `trying the server again now`.
The message for **only the server** appears only when that attempt fails as well. This way the admin team gets no
short false alarm after a network outage, and the message goes away sooner.

With **no network**, the client also looks every second whether Windows has a network again and then asks the server at
once (`network is back, trying the server again now`). This causes no network traffic. If that attempt does not work yet,
the message stays until the next round.

A connection to the server that is already open keeps working, even if DNS or a firewall rule fails afterwards. The
client therefore only notices a DNS outage when it has to open a new connection, for example after a restart or when
the server closes the connection. That is intended: as long as the server can be reached, there is no outage to
report.

You choose **admin recipients** like the recipients of a message: computers, AD users, groups and OUs, Entra ID,
notification groups. The server decides for each computer and user whether they belong to them and sends only this
yes or no with *Title* and *Text* of this cause. So groups are not resolved on the computers, and no computer
gets a list of people. As the client keeps the answer in `offline.json`, it also applies after a restart without the
server. When a group changes, that applies from the server's next answer.

Without an admin recipient, **nobody** hears that only the server is down – unlike for a message, an empty choice does
not mean "everyone" here. The settings then show a warning right at the field.

There is deliberately no webhook to the admin team triggered by the client: its address would have to be readable on
every computer for every user and could be misused. Also watch the server with your monitoring (`GET /health`) – the
clients only notice an outage while they are running. Which computers stopped contacting the server is shown in the
[overview under Computers](windows-client.md#computers-that-stopped-reporting).

## Sounds

**Settings → Bar and sounds**: for each kind – silent alarm, outage, degraded, notice, resolved – choose

- *No sound* (default),
- a Windows sound (`SystemHand`, `SystemExclamation`, `SystemAsterisk`, `SystemNotification`, `SystemDefault`,
  `Notification.Default`, `Notification.IM`, `Notification.Mail`, `Notification.Reminder`, `Notification.SMS`), or
- *Own sound (WAV)*: upload a WAV file up to 1 MB. *Listen* plays it in the browser.

How it sounds on the desks:

- One sound per new message: the one of the most urgent new kind. A message that was on screen and is resolved plays
  the sound for "resolved".
- Messages that are already there when the client starts make no sound.
- Windows sounds follow the computer's sound scheme and volume – muted stays muted.
- Own sounds are downloaded once and kept in `%LOCALAPPDATA%\Notiflag\sounds`.
- The computer that raised a silent alarm plays nothing.

## Language

*Settings → Appearance → Language* sets the language of the web UI **and** of every standard text the desktops show:
labels, the silent alarm's title and message, the texts for taking care of an alarm, and the TEST ALARM prefix.
Whatever you type into those fields yourself stays as it is; empty fields follow the language.

Built in:

| Code | Language | | Code | Language |
|---|---|---|---|---|
| `en` | English | | `ja` | 日本語 (Japanese) |
| `de` | Deutsch (German) | | `ko` | 한국어 (Korean) |
| `es` | Español (Spanish) | | `nl` | Nederlands (Dutch) |
| `fr` | Français (French) | | `pl` | Polski (Polish) |
| `it` | Italiano (Italian) | | `pt-br` | Português (Brasil) |
| `tr` | Türkçe (Turkish) | | `zh-hans` | 简体中文 (Simplified Chinese) |

English and German are maintained with the product. The others are machine translations, marked as such in the
list – corrections are welcome (see below).

### Adding or changing a language

The panel **Languages** under *Settings → Appearance → Rarely needed* lists every language with how many texts are still missing.

- **Change texts of a built-in language:** *Download* it, edit the texts you want, upload the file with the same code.
  Only what is in your file replaces the built-in texts; *Remove own file* goes back to them.
- **Add a language:** *Download English template*, translate the values (keep the keys), upload it with a new code
  such as `sv` or `pt-pt`. Texts you have not translated yet are shown in English.
- Uploaded files are kept in `LOCALES_DIR` (default `/data/locales`, inside the data volume). You can also place
  `<code>.json` there by hand; it shows up the next time the settings page is opened.

The file is flat JSON. `_meta` is optional and gives the name shown in the language menu:

```json
{
  "_meta": { "code": "sv", "name": "Svenska", "author": "Your name", "reviewed": true },
  "save": "Spara",
  "cancel": "Avbryt"
}
```

Keep placeholders such as `{user}`, `{computer}` or `{n}` exactly as in English – the upload names every text where
they differ. Keys that Notiflag does not know are ignored, so a file made for a newer version still loads.

**Texts with a number** may hold the plural forms of your language instead of one string; `other` is required, the
others are the categories of the language (`zero`, `one`, `two`, `few`, `many`), and one form may leave out the number:

```json
"rules_deleted": { "one": "{count} regel raderad.", "other": "{count} regler raderade." }
```

A plain string still works and is used for every number. Files with plural forms need Notiflag 0.11 or later.

**Sharing a translation:** open a [translation issue](https://github.com/GerryCrooked/notiflag/issues/new?template=translation.yml)
with your corrections or the JSON file attached; pull requests are not accepted (see `CONTRIBUTING.md`). The
maintainer takes the texts over; the tests check that every built-in language has all texts with the same
placeholders.
