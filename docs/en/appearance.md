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

## Branding

| Setting | Default | Notes |
|---|---|---|
| *Name* | Notiflag | Shown in the web UI (and to the service provider in the hub). At most 70 characters |
| *Subtitle* | standard text of the language | Line below the name in the web UI. At most 140 characters |
| *Colour* | `#1f3a5f` | Colour of the side rail in the web UI |
| *Language* | English | Language of the web UI and of the standard texts on the bar (see below) |
| *Logo* | – | PNG, JPEG or WebP, at most 1 MB. *Remove logo* resets it |

## The bar

**Settings → Bar**:

| Setting | Default | Range | Notes |
|---|---|---|---|
| *Position* | Top | Top, Bottom | |
| *Height (px)* | 44 | 24–160 | Normal height, scaled per monitor DPI |
| *Height when new (px)* | 88 | height – 300 | A new message first appears taller … |
| *…for (s)* | 5 | | … and shrinks after this time |
| *Show "Resolved" for (s)* | 90 | 0–3600 | How long the green "Resolved" bar stays |
| *Show on every monitor* | on | | Off = primary monitor only |
| *Stay visible above full-screen windows* | on | | See [Windows client](windows-client.md#full-screen-windows-and-remote-desktop) |
| *When a Remote Desktop session fills a monitor* | Hide | | Hide, show on top, or (experimental) take out of full screen |
| *Labels in front of the title* | standard text of the language | | The label in front of the title per kind. Empty: “Outage”, “Degraded”, “Notice”, “Resolved”, “Silent alarm” in the server language |

The preview at the top of the **Messages** page shows the bar with these settings.

## Server not reachable

Without this setting, clients that lose the server keep showing the last known state – and nothing else;
`server unreachable` only appears in the [client log](windows-client.md#log). Under **Settings → Bar → Server not
reachable** you can have them show a message of your own after a while.

| Setting | Default | Range | Notes |
|---|---|---|---|
| *Show a message when the server cannot be reached* | off | | Off = everything as before. The fields below are greyed out then |
| *Show it after* | 3 minutes | 1–60 minutes or 2–100 failed connection attempts | The server limits values outside |
| *Kind of message* | Warning | Info, warning, outage | Colour and label as for normal messages |
| *Title* | "Network problem" | up to 120 characters | Empty: standard text in the server language |
| *Text* | "The connection to the status server is interrupted. IT knows about it – no need to call." | up to 1500 characters | `{since}` becomes the time (HH:MM) of the first failed attempt |

A preview below the fields shows how the message looks in the bar.

How the client behaves:

- **Minutes** count from the first failed attempt. If the client has not reached the server since it started (restart
  or sign-in while the server is away), they count from the start of the client.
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

### Cross-check: the network, or only the server?

If the server runs in the cloud, for example, and fails while the customer's network works, IT has a problem – the
users do not. For this you enter up to 5 **cross-check targets**, each with a name for the log:

- `host:port` for a TCP connection, e.g. `dc01.example.local:445` or `8.8.8.8:53`
- a web address, e.g. `https://www.example.com`. Any answer counts as reachable, 4xx and 5xx too; only a timeout,
  DNS or connection error counts as not reachable.

Best enter at least one local target (domain controller, file server) and one outside your network.

Once the threshold is reached, the client checks all targets at the same time, 3 seconds each, and repeats this at
most every 30 seconds while the server is away:

| Notiflag server | Targets | Assessment | Shown |
|---|---|---|---|
| not reachable | none entered | cannot tell | message for everyone |
| not reachable | at least one not reachable | network or internet outage | message for everyone |
| not reachable | **all** reachable | only the Notiflag server has a problem | **only** the admin message for admin recipients; everyone else sees nothing new |

When the result changes, the display changes with the next check. When the server is back, both messages disappear at
once. Until the first check is done (a little over 3 seconds), the client shows nothing yet.

You choose **admin recipients** like the recipients of a message: computers, AD users, groups and OUs, Entra ID,
notification groups. The server decides for each computer and user whether they belong to them and sends only this
yes or no with *Title for admins* and *Text for admins* (empty: "Notiflag server not reachable" / "The network works,
but the Notiflag server has not answered since {since}. Please check the server."). So groups are not resolved on the
computers, and no computer gets a list of people. As the client keeps the answer in `offline.json`, it also applies
after a restart without the server. When a group changes, that applies from the server's next answer.

There is deliberately no webhook to the admin team triggered by the client: its address would have to be readable on
every computer for every user and could be misused. Also watch the server with your monitoring (`GET /health`) – the
clients only notice an outage while they are running.

## Sounds

**Settings → Sounds**: for each kind – silent alarm, outage, degraded, notice, resolved – choose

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

*Settings → Branding → Language* sets the language of the web UI **and** of every standard text the desktops show:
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

The panel **Languages** under *Settings → General* lists every language with how many texts are still missing.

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
