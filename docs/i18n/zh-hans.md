# Chinesisch (vereinfacht) (zh-hans): Prüfung 0.11

Maschinell geprüft, nicht von Muttersprachlern. Spalten: Schlüssel, alter Text, neuer Text, blinde Rückübersetzung des neuen Texts (von einem Agenten ohne Kenntnis des Originals), Grund. **!** = besonders kritischer Text (stiller Alarm, Löschen, Ersetzen, Leiste), **?** = unsicher.

| Schlüssel | Alt | Neu | Rückübersetzung | Grund |
|---|---|---|---|---|
| **!** `alarm_cooldown` | 忽略重复的时间（秒） | 忽略重复触发的时长（秒） | Dauer, in der wiederholtes Auslösen ignoriert wird (Sekunden) | Hölzern und unklar, was „重复“ ist und dass eine Dauer gemeint ist. |
| **!** `alarm_escalation_short` | 升级 | 逐级升级 | Stufenweise Eskalation | Glossar: 逐级升级. Allein steht 升级 in Software meist für „Update/Upgrade“. |
| **!** `alarm_minutes` | 结束时间（分钟，0 = 解决时） | 自动结束时长（分钟，0 = 解决时结束） | Dauer bis zum automatischen Beenden (Minuten, 0 = endet bei Lösung) | 结束时间 heißt „Endzeitpunkt“, das Feld verlangt eine Dauer in Minuten. |
| **!** `alarm_placeholders` | {user} 和 {computer} 会替换为按键的人和所在位置。 | {user} 和 {computer} 会替换为触发警报的人及其计算机。 | {user} und {computer} werden durch die Person, die den Alarm ausgelöst hat, und deren Computer ersetzt. | „所在位置“ = Ort/Standort; {computer} ist aber der PC-Name, nicht ein Ort. |
| **!** `alarm_rules_hint` | 使用规则后，警报会根据触发者发送给不同的接收者。从上到下，第一条匹配的规则生效；若无匹配，则使用上方的设置。此处的更改立即生效，但不会影响已打开的警报。 | 使用规则后，警报会根据触发者发送给不同的接收者。从上到下，第一条匹配的规则生效；若无匹配，则使用上方的设置。此处的更改立即生效，但不会影响尚未关闭的警报。 | Mit Regeln wird der Alarm je nach Auslöser an unterschiedliche Empfänger gesendet. Von oben nach unten gilt die erste passende Regel; gibt es keine, werden die Einstellungen oben verwendet. Änderungen hier wirken sofort, beeinflussen aber keine noch nicht geschlossenen Alarme. | 已打开 = „geöffnet“ (wie ein Fenster); überall sonst heißt ein offener Alarm 未关闭. |
| **!** `alarm_steps_none` | 不升级 | 不逐级升级 | Keine stufenweise Eskalation | Glossar: 逐级升级; 不升级 kann als „nicht aktualisieren“ gelesen werden. |
| **!** `alarm_test_as` | 以 {user} 的身份检查 | 已按 {user} 的身份检查 | In der Identität von {user} geprüft | Ergebnisangabe (geprüft als), nicht Aufforderung; ohne 已 liest es sich wie ein Befehl. |
| **!** `alarm_test_hint` | 测试警报会经过所有环节 – 接收者、“我来处理”、备用接收者和升级 – 但标题中会带有“测试警报”，并且绝不会耽误真实警报。 | 测试警报会经过所有环节 – 接收者、“我来处理”、备用接收者和升级 – 但标题中会带有“测试警报”，并且绝不会妨碍真实警报。 | Der Testalarm durchläuft alle Schritte – Empfänger, „Ich kümmere mich“, Ersatzempfänger und Eskalation –, trägt aber „Testalarm“ im Titel und behindert niemals einen echten Alarm. | 耽误 = verzögern/versäumen; gemeint ist, dass ein Probealarm einen echten Alarm nie aufhält/blockiert. |
| **!** `alarm_went_step` | 已升级：第 {n} 级 | 已逐级升级：第 {n} 级 | Stufenweise eskaliert: Stufe {n} | Glossar: 逐级升级; 已升级 allein liest sich wie „wurde aktualisiert“. |
| **!** `alarm_which_account` | 无法检查 Entra ID 组：该用户在此计算机上尚无已验证的帐户。 | 无法检查 Entra ID 组：该用户在此计算机上尚无已验证的账户。 | Entra-ID-Gruppen können nicht geprüft werden: Dieser Benutzer hat auf diesem Computer noch kein bestätigtes Konto. | 帐户 → normgerechte Schreibung 账户. |
| **!** `alarm_which_hint` | 不会发送任何内容。未填写用户时，以该计算机上最后出现的用户为准。 | 不会发送任何内容。未填写用户时，以最近登录该计算机的用户为准。 | Es wird nichts gesendet. Ist kein Benutzer angegeben, gilt der zuletzt an diesem Computer angemeldete Benutzer. | „最后出现的用户“ (zuletzt erschienener Benutzer) ist unklar; gemeint ist der zuletzt angemeldete Benutzer. |
| **!** `claim_hint_label` | 接手的点击 | 点击接手 | Klicken zum Übernehmen | „接手的点击“ (der Klick des Übernehmens) ist Übersetzungschinesisch. |
| **!** `clear_hint_label` | 解除警报的点击 | 点击解除警报 | Klicken zum Entwarnen | Gleiche hölzerne Konstruktion wie claim_hint_label. |
| **!** **?** `resolved_seconds` | 解除提示显示时长（秒） | 解除警报提示显示时长（秒） | Anzeigedauer des Entwarnungshinweises (Sekunden) | Glossar: Entwarnung = 解除警报; „解除提示“ ist ein vierter, unklarer Begriff dafür. |
| **!** `stage_many` | 条消息正在显示 | {count} 条消息正在显示 | {count} Meldungen werden angezeigt | Zahl steht jetzt im Text ({count}) statt davor; mit Mehrzahlformen, wo die Sprache sie braucht. Vorher wurde die Zahl im Code vorangestellt, z. B. „2 komunikatów“ statt „2 komunikaty“. |
| **!** `stage_unseen_note` | 只要有一位接收者上线，就会看到此栏。 | 只要有一位接收者上线，就会看到此通知栏。 | Sobald ein Empfänger online ist, sieht er diese Benachrichtigungsleiste. | Glossar: Leiste = 通知栏 (此栏 kann auch Spalte/Feld meinen). |
| **?** `by` | 操作者 | 来自 | Von | Auf der Seite „10:46 操作者 API“ – Etikett „Ausführender“ mitten in der Zeile wirkt unnatürlich; 来自 liest sich als „10:46 von API“. |
| `computers_30d` | 最近 30 天的计算机 | 过去 30 天内的计算机：{count} 台 | Computer in den letzten 30 Tagen: {count} Stück | Zahl steht jetzt im Text ({count}) statt davor; mit Mehrzahlformen, wo die Sprache sie braucht. Vorher wurde die Zahl im Code vorangestellt, z. B. „2 komunikatów“ statt „2 komunikaty“. |
| `connected_now` | 当前已连接 | 当前已连接：{count} 台 | Derzeit verbunden: {count} Stück | Zahl steht jetzt im Text ({count}) statt davor; mit Mehrzahlformen, wo die Sprache sie braucht. Vorher wurde die Zahl im Code vorangestellt, z. B. „2 komunikatów“ statt „2 komunikaty“. |
| `entra_count` | {n} 台具有已验证的 Entra ID 帐户 | {n} 台计算机具有已验证的 Entra ID 账户 | {n} Computer haben ein bestätigtes Entra-ID-Konto | Zählwort 台 ohne Substantiv; 帐户 → 账户. |
| `err_alarm_gone` | 没有这样的未关闭警报 | 没有此类未关闭的警报 | Kein solcher nicht geschlossener Alarm vorhanden | „没有这样的未关闭警报“ klingt nach wörtlicher Übersetzung. |
| `err_integration` | 名称为必填项；无匹配项必须为 draft、publish 或 ignore | 名称为必填项；“没有匹配规则的告警”必须为 draft、publish 或 ignore | Name ist Pflichtfeld; „Alarme ohne passende Regel“ muss draft, publish oder ignore sein | „无匹配项“ ist als Feldname unverständlich; das Feld heißt in der Oberfläche 没有匹配规则的告警. |
| `err_rules_max` | 规则过多，每种最多 | 规则过多，每种规则的上限为 | Zu viele Regeln, die Obergrenze je Regelart beträgt | Die Zahl wird angehängt; „每种最多 5000“ ohne Zählwort 条 ist holprig, „上限为 5000“ ist korrekt ohne Zählwort. |
| **?** `everyone_here` | 仅限直接连接到此中心的计算机 | 仅限直接连接到此 Hub 的计算机 | Nur Computer, die direkt mit diesem Hub verbunden sind | 中心 (Zentrum) ist als Bezeichnung für den Hub des Dienstleisters nicht erkennbar; Hub als Produktbegriff beibehalten. |
| `integrations_hint` | 每个监控系统一个 Webhook。出现问题时打开消息，恢复后将其解决。 | 每个监控系统一个 Webhook。出现问题时会创建一条消息；监控系统报告问题已修复后，该消息会自动解决。 | Ein Webhook pro Überwachungssystem. Bei einem Problem wird eine Meldung erstellt; meldet das Überwachungssystem die Behebung, wird die Meldung automatisch gelöst. | 打开 = (Datei/Fenster) öffnen; gemeint ist anlegen. Subjekt des Behebens fehlte. |
| `kind_host_pattern` | 计算机模式 | 计算机名称模式 | Muster für Computernamen | 计算机模式 liest sich als „Computermodus“; gemeint ist ein Muster für Computernamen. |
| **?** `license_note_hub` | 中心需要中心许可证。请将其填写为 LICENSE_KEY。 | Hub 需要 Hub 许可证。请将其填写为 LICENSE_KEY。 | Der Hub benötigt eine Hub-Lizenz. Bitte tragen Sie sie als LICENSE_KEY ein. | Wie everyone_here: Hub als erkennbarer Produktbegriff statt 中心. |
| **?** `license_state_wrong_kind` | 适用于另一种类型（服务器/中心） | 适用于另一种类型（服务器/Hub） | Gilt für einen anderen Typ (Server/Hub) | Wie everyone_here. |
| `login_hint_directory` | 请使用您的目录帐户。只有管理员组成员才能登录。 | 请使用您的目录账户。只有管理员组成员才能登录。 | Bitte verwenden Sie Ihr Verzeichniskonto. Nur Mitglieder der Administratorgruppe können sich anmelden. | 帐户 → normgerechte Schreibung 账户 (Festland). |
| `m365_ok` | Microsoft 365 已于 {when} 检查，{count} 个未解决问题 | Microsoft 365 已于 {when} 检查，{count} 个未解决的故障 | Microsoft 365 am {when} geprüft, {count} ungelöste Störungen | Glossar: Störung = 故障. |
| `pattern_hint` | 通配符：* 和 ?。与 "主机/服务"、告警键及其标题进行比较。 | 通配符：* 和 ?。将与“主机/服务”、告警键和标题进行比较。 | Platzhalter: * und ?. Wird mit „Host/Dienst“, Alarmschlüssel und Titel verglichen. | ASCII-Anführungszeichen statt chinesischer; „及其标题“ (sein Titel) hat keinen klaren Bezug. |
| `rdp_mode_hint` | 适用于经典远程桌面客户端。“隐藏”（默认）要求您的会话主机上也安装客户端 – 否则全屏会话中的用户看不到任何消息；这种情况下请选择“在其上方显示通知栏”。跨多个显示器的会话会在每个显示器上隐藏通知栏。“退出全屏”仅对单显示器会话生效，并在解除警报后恢复全屏。 | 适用于经典远程桌面客户端。“隐藏”（默认）要求您的会话主机上也安装客户端 – 否则全屏会话中的用户看不到任何消息；这种情况下请选择“在其上方显示通知栏”。跨多个显示器的会话会在每个显示器上隐藏通知栏。“退出全屏”仅对单显示器会话生效，并在消息解决后恢复全屏。 | Gilt für den klassischen Remotedesktop-Client. „Ausblenden“ (Standard) erfordert, dass der Client auch auf Ihrem Sitzungshost installiert ist – sonst sehen Benutzer in Vollbildsitzungen keine Meldungen; wählen Sie in diesem Fall „Benachrichtigungsleiste darüber anzeigen“. Sitzungen über mehrere Monitore blenden die Leiste auf jedem Monitor aus. „Vollbild verlassen“ wirkt nur bei Sitzungen mit einem Monitor und stellt nach Lösung der Meldung das Vollbild wieder her. | Es geht um normale Meldungen; 解除警报 („Alarm aufheben“) passt hier nicht. |
| `sounds_hint` | 出现新消息时桌面会播放声音 – 只为最紧急的新消息播放一次。Windows 声音遵循每台计算机的声音方案和音量。自定义声音：WAV，最大 1 MB。触发静默警报的计算机上永远不会播放。 | 出现新消息时，各计算机会播放提示音 – 只为最紧急的新消息播放一次。Windows 声音遵循每台计算机的声音方案和音量。自定义声音：WAV，最大 1 MB。触发静默警报的计算机上永远不会播放。 | Bei einer neuen Meldung spielt jeder Computer einen Hinweiston – nur einmal für die dringendste neue Meldung. Windows-Töne folgen dem Soundschema und der Lautstärke jedes Computers. Benutzerdefinierter Ton: WAV, höchstens 1 MB. Auf dem Computer, der den stillen Alarm ausgelöst hat, wird nie etwas abgespielt. | „桌面会播放声音“ (der Desktop spielt) ist wörtlich übersetzt und unnatürlich. |
| `sub_groups` | 组 | 通知组 | Benachrichtigungsgruppen | Reiter „组“ allein ist mit AD-Gruppen (kind_group = 组) verwechselbar; Seite heißt 通知组 (Glossar). |

## Für Muttersprachler

- `resolved_seconds`: Glossar: Entwarnung = 解除警报; „解除提示“ ist ein vierter, unklarer Begriff dafür.
- `computers_30d`: Auf der Seite steht die Zahl davor („2 最近 30 天的计算机“): ohne Zählwort 台 holprig.
- `by`: Auf der Seite „10:46 操作者 API“ – Etikett „Ausführender“ mitten in der Zeile wirkt unnatürlich; 来自 liest sich als „10:46 von API“.
- `everyone_here`: 中心 (Zentrum) ist als Bezeichnung für den Hub des Dienstleisters nicht erkennbar; Hub als Produktbegriff beibehalten.
- `license_note_hub`: Wie everyone_here: Hub als erkennbarer Produktbegriff statt 中心.
- `license_state_wrong_kind`: Wie everyone_here.
- resolved_seconds: dem Glossar angeglichen (解除警报提示), wirkt aber für normale Störungsmeldungen schief – siehe glossary_notes.
- bar_label_resolved = 已恢复 (wiederhergestellt) weicht vom Glossar (解除警报) ab, ist für Störungen aber natürlich; nicht geändert. Bei einem stillen Alarm sollte ein Muttersprachler prüfen, ob 已恢复 auf der grünen Leiste passt.
- computers_30d und by werden mit Zahl bzw. Zeit/Name zusammengesetzt; Reihenfolge im Code bitte auf der Seite prüfen (z. B. „2 台计算机（最近 30 天） · 0 当前已连接“, „10:46 来自 API“).
- Hub statt 中心 (everyone_here, license_note_hub, license_state_wrong_kind): bewusste Entscheidung für den Produktbegriff, Muttersprachler sollte bestätigen.
- alarm_rule_everyone_hint beginnt mit „对于机密警报：“ – wie im Original („Für vertrauliche Alarme“), liest sich aber, als gäbe es eine eigene Kategorie vertraulicher Alarme. Nicht geändert, da das Original es genauso sagt.
- alarm_test_prefix „测试警报 – “: der deutsche Text hebt PROBEALARM in Großbuchstaben hervor; im Chinesischen fehlt die Hervorhebung. Eventuell „【测试警报】“ erwägen.

## Hinweise zum Glossar

- Entwarnung = 解除警报 („Alarm aufheben“) passt nur zum stillen Alarm. Für normale Meldungen (Störung behoben, grüne Leiste, Ton-Kategorie, „Entwarnung anzeigen für“) liest es sich, als gäbe es einen Alarm aufzuheben. Vorschlag: für die Meldungs-Art 已恢复/恢复正常 (wie bar_label_resolved), 解除警报 nur beim stillen Alarm. Derzeit stehen für dieselbe Sache 解除警报, 已恢复, 已解决, 解决 nebeneinander.
- Hinweis = 通知 ist mehrdeutig: 通知 steckt auch in 通知栏 (Leiste), 通知组 (Benachrichtigungsgruppe) und Browser-Benachrichtigungen. Vorschlag 提示 oder 信息 für die Art „Hinweis“.
- Schlagwörter = 关键词 („Suchbegriffe“). Für Filter-Etiketten mit tag:-Syntax ist in chinesischer Software 标签 üblich und eindeutiger.
- Eskalation = 逐级升级 ist korrekt, aber in Kurzformen fällt man leicht auf 升级 zurück, das in Software „Update/Upgrade“ bedeutet. Glossar könnte ausdrücklich festhalten: nie 升级 allein.
- Hub fehlt im Glossar; die Übersetzung nutzte 中心 (Zentrum), was nicht als Hub des Dienstleisters erkennbar ist. Vorschlag: Hub als Produktbegriff unübersetzt lassen.
