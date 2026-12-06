# Community-Beiträge

Beide Beiträge nennen offen, dass Notiflag ein eigenes Projekt ist. Ziel ist eine sachliche Diskussion über das
Problem, nicht Werbung.

**administrator.de – nicht so posten.** Diskussionsrichtlinien (https://administrator.de/help/8, Regel 4):
„Kommerzielle Werbung in Beiträgen und Kommentaren ist verboten“; Nutzungsbedingungen
(https://administrator.de/help/80, Abschnitt 5): „Jede gewerbliche Nutzung der Administrator-Webseite ist
unzulässig.“ Notiflag verkauft Lizenzen, also kommerziell. Erlaubt sind: Homepage im Mitgliederprofil, ein
bezahlter, als [Anzeige] gekennzeichneter **Showcase** (https://administrator.de/showcase/prices/) oder der
Leitfaden für Firmen (https://administrator.de/help/73). Den Text unten nur verwenden, wenn der Betreiber es
vorher ausdrücklich erlaubt – oder die Frage ohne Produktnennung stellen.

**Reddit r/sysadmin:** Die Regeln konnte ich nicht abrufen (reddit.com sperrt das). Vor dem Posten die Regeln
in der Seitenleiste selbst lesen; Vendor-Beiträge sind dort oft eingeschränkt.

## administrator.de (DE)

**Titel:** Störungen allen Anwendern zeigen, bevor das Telefon klingelt – wie macht ihr das?

> Hallo zusammen,
>
> ein Klassiker bei uns: Der Mailserver hängt, das Monitoring weiß es nach einer Minute – und die nächste
> halbe Stunde geht für Anrufe und Tickets „Geht bei euch Outlook?“ drauf. Rundmails helfen nicht (Mail ist
> ja kaputt), Intranet-Banner liest niemand, und Teams ist auch nicht immer da.
>
> Ich habe dafür ein eigenes Tool gebaut, deshalb vorweg: **Das ist mein Projekt**, ich bin also befangen.
> Notiflag zeigt eine schmale farbige Leiste am Rand jedes Windows-Desktops, solange etwas gestört, eingeschränkt
> oder geplant ist, und eine grüne Entwarnung, wenn es vorbei ist. Die Meldungen kommen automatisch aus Zabbix,
> Checkmk, PRTG & Co. (Problem öffnet, Recovery schließt) oder per Klick aus einer Weboberfläche. Server läuft
> selbst gehostet in Docker, bis 10 PCs kostenlos.
>
> Mich interessiert aber vor allem, wie ihr das löst:
> - Informiert ihr Anwender überhaupt aktiv bei Störungen, und über welchen Kanal?
> - Wer entscheidet bei euch, ob eine Monitoring-Meldung an alle geht?
> - Was hat sich bewährt, was nicht?
>
> Doku und Integrationen, falls es jemanden interessiert: https://notiflag.de/doku/

## Reddit r/sysadmin (EN)

**Title:** How do you tell all users about an outage when e-mail is the thing that's down?

> Recurring situation: monitoring knows within a minute that something is broken, but the helpdesk spends the
> next half hour answering "is Outlook down for you too?". A mass e-mail doesn't work when mail is the outage,
> intranet banners get ignored, and not everyone has Teams open.
>
> Disclosure: I built a tool for this, so I'm biased. **It's my own project.** It puts a slim coloured bar at the
> edge of every Windows desktop while something is down or under maintenance and shows a green all-clear when
> it's over. Messages come from Zabbix/Checkmk/PRTG webhooks (problem opens, recovery closes) or from a web UI.
> Self-hosted, Docker, free up to 10 PCs.
>
> But I'm more interested in what works for you:
> - Do you proactively notify users during outages? Which channel?
> - Who decides whether a monitoring alert goes to everyone?
> - Anything you tried that users actually noticed?
>
> Docs if anyone wants to look: https://notiflag.de/en/docs/
