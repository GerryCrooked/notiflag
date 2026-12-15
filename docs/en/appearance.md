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
