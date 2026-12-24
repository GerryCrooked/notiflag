# AI template: rules for monitoring messages

With this template you let an AI assistant prepare an import file for Notiflag, for example from a list of your servers and services or from typical alert texts.

## Contents

- `prompt.md`: text for the AI. Paste your documents at the bottom. It already names the kinds of recipients, the notification groups and the sources of your Notiflag server at the time of the download.
- `notiflag-monitoring-rules.v2.schema.json`: the exact file format. Give it to the AI.
- `example.json`: typical rules. Give it to the AI.

## Data protection

- Only pass on server and service names, group names and object IDs. **No lists of users or members**, no email addresses, no phone numbers.
- Only use an AI service that your company has approved for such data.
- From your Notiflag, this template only contains the names of the notification groups and sources and which kinds of recipients are switched on.

## Afterwards

1. Save the AI's file and open it in Notiflag under Rules → Monitoring with "Import…".
2. Notiflag checks every rule and shows a preview. Nothing is stored before "Apply".
3. If the preview reports problems, give them back to the AI and let it correct the file.
4. Read the order once more yourself: the first rule that fits, from the top, applies. Notiflag marks rules that can never apply.
5. Under "Earlier states…" you can get back the state before the import.
