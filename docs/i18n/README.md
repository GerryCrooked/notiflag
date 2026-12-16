# Übersetzungen: Glossar und Prüfung

Die Oberfläche gibt es in 12 Sprachen. Deutsch und Englisch sind die Quelle, die übrigen zehn sind maschinell übersetzt. Für 0.11 wurden sie so geprüft:

1. Glossar mit festen Begriffen und fester Anrede je Sprache (unten).
2. Jede Seite der laufenden Oberfläche in jeder Sprache als Text und Bildschirmfoto ausgegeben.
3. Blind zurückübersetzt: Ein eigener Agent ohne Kenntnis des Originals übersetzt alle Texte ins Deutsche zurück.
4. Ein zweiter Agent vergleicht den Sinn mit dem Original und korrigiert; streng zuerst stiller Alarm, Übernahme, Entwarnung, Löschrückfragen, „Alle ersetzen“ und die Beschriftungen der Leiste.
5. Alle geänderten Texte erneut blind zurückübersetzt und nachgebessert.
6. Technisch geprüft: `scripts/i18n-check.py` (Schlüssel, Platzhalter, leere Texte, Mehrzahlformen) und `tests/ui/languages.spec.js` (nichts abgeschnitten, nichts überlappt, keine offenen Platzhalter) laufen in der Pipeline.

Das ersetzt keine Muttersprachler: `_meta.reviewed` bleibt `false`, bis ein Mensch eine Sprache geprüft hat. Korrekturen sind willkommen.

## Ergebnis

| Sprache | Geänderte Texte | davon kritisch | Für Muttersprachler |
|---|---|---|---|
| [Spanisch](es.md) | 26 | 13 | 6 |
| [Französisch](fr.md) | 46 | 21 | 6 |
| [Italienisch](it.md) | 37 | 13 | 7 |
| [Japanisch](ja.md) | 47 | 26 | 7 |
| [Koreanisch](ko.md) | 57 | 33 | 7 |
| [Niederländisch](nl.md) | 30 | 14 | 10 |
| [Polnisch](pl.md) | 33 | 14 | 7 |
| [Portugiesisch (Brasilien)](pt-br.md) | 37 | 14 | 9 |
| [Türkisch](tr.md) | 30 | 16 | 6 |
| [Chinesisch (vereinfacht)](zh-hans.md) | 34 | 16 | 12 |

## Anrede

| Sprache | Anrede |
|---|---|
| de | du |
| en | you |
| es | tú (informell, wie in moderner Software üblich) |
| fr | vous |
| it | tu (informell, wie in moderner Software üblich) |
| ja | です/ます調 |
| ko | 합니다/하세요 (존댓말) |
| nl | je (informell, wie in moderner Software üblich) |
| pl | 2. Person Singular im Imperativ, sonst unpersönlich (wie in Microsoft-Software) |
| pt-br | você |
| tr | siz |
| zh-hans | 您 oder ohne Anrede; nur vereinfachte Zeichen |

## Feste Begriffe

| Begriff | en | es | fr | it | ja | ko | nl | pl | pt-br | tr | zh-hans |
|---|---|---|---|---|---|---|---|---|---|---|---|
| stiller Alarm | Silent alarm | Alarma silenciosa | Alarme silencieuse | Allarme silenzioso | サイレントアラーム | 무음 경보 | Stil alarm | Cichy alarm | Alarme silencioso | Sessiz alarm | 静默警报 |
| Entwarnung (nur stiller Alarm) | All-clear | Fin de alarma | Fin d’alerte | Cessato allarme | 解除 | 경보 해제 | Alles veilig | Odwołanie | Encerrado | Tehlike geçti | 解除警报 |
| Behoben (Meldungen: Art, Leiste) | Resolved | Resuelto | Résolu | Risolto | 復旧 | 해결됨 | Opgelost | Rozwiązano | Resolvido | Çözüldü | 已恢复 |
| Als behoben markieren (Knopf, Meldung) | Resolve | Resolver | Résoudre | Risolvi | 解決 | 해결 | Oplossen | Rozwiąż | Resolver | Çöz | 解决 |
| Entwarnen (Knopf, stiller Alarm) | Give the all-clear | Enviar fin de alarma | Envoyer la fin d’alerte | Invia cessato allarme | 解除を送信 | 경보 해제 | Alles veilig melden | Odwołaj alarm | Encerrar alarme | Tehlikenin geçtiğini bildir | 解除警报 |
| Leiste | Bar | Barra | Barre | Barra | バー | 표시줄 | Balk | Pasek | Barra | Çubuk | 通知栏 |
| Störung | Outage | Interrupción | Panne | Guasto | 障害 | 장애 | Storing | Awaria | Indisponível | Kesinti | 故障 |
| Einschränkung | Degraded | Degradado | Perturbation | Rallentamento | 一部障害 | 성능 저하 | Verstoring | Utrudnienia | Instável | Aksaklık | 服务降级 |
| Hinweis | Notice | Aviso | Information | Avviso | お知らせ | 공지 | Mededeling | Informacja | Aviso | Bilgi | 通知 |
| Empfänger | Recipients | Destinatarios | Destinataires | Destinatari | 受信者 | 수신자 | Ontvangers | Odbiorcy | Destinatários | Alıcılar | 接收者 |
| Regeln | Rules | Reglas | Règles | Regole | ルール | 규칙 | Regels | Reguły | Regras | Kurallar | 规则 |
| Schlagwörter | Keywords | Palabras clave | Mots-clés | Parole chiave | キーワード | 키워드 | Trefwoorden | Słowa kluczowe | Palavras-chave | Anahtar kelimeler | 关键词 |
| Dienstleister | service provider | proveedor de servicios | prestataire | fornitore di servizi | サービス事業者 | 서비스 제공업체 | dienstverlener | usługodawca | provedor de serviços | hizmet sağlayıcı | 服务提供商 |
| Meldungen | Messages | Mensajes | Messages | Messaggi | メッセージ | 메시지 | Meldingen | Komunikaty | Mensagens | Bildirimler | 消息 |
| Benachrichtigungsgruppe | Notification group | Grupo de notificación | Groupe de notification | Gruppo di notifica | 通知グループ | 알림 그룹 | Meldingsgroep | Grupa powiadomień | Grupo de notificação | Bildirim grubu | 通知组 |
| Ich kümmere mich (Übernahme) | I'll take care of it | Me encargo yo | Je m’en occupe | Me ne occupo io | 対応します | 제가 처리하겠습니다 | Ik pak het op | Zajmę się tym | Eu cuido disso | Ben ilgileniyorum | 我来处理 |
| Eskalation | escalation | escalado | escalade | escalation | エスカレーション | 단계적 확대 | escalatie | eskalacja | escalonamento | yükseltme | 逐级升级 |
| Frühere Stände / Rückgängig (Regellisten) | Earlier states / Undo | Versiones anteriores / Deshacer | Versions précédentes / Annuler la modification | Versioni precedenti / Annulla modifica | 以前の状態 / 元に戻す | 이전 상태 / 되돌리기 | Eerdere versies / Ongedaan maken | Wcześniejsze wersje / Cofnij | Versões anteriores / Desfazer | Önceki sürümler / Geri al | 以前的版本 / 撤销 |

## Entwarnung und Behoben

Fast alle Prüfungen meldeten unabhängig voneinander: Das Wort für „Entwarnung“ passt zum stillen Alarm, klang aber
bei einer behobenen IT-Störung übertrieben (z. B. „Cessato allarme“, „Tehlike geçti“), und für denselben Zustand
standen zwei oder drei Wörter nebeneinander. Seit 0.11 gilt in allen Sprachen:

- **Meldungen** enden mit **Behoben** (Art, grüne Leiste, Töne, Anzeigedauer, Verlauf; Knopf *Als behoben markieren*).
- **Der stille Alarm** endet mit der **Entwarnung** (Knopf *Entwarnen* in der Liste und auf der Leiste, „entwarnt“).

## Rückgängig (0.11, A5)

Die neuen Texte für „Rückgängig“ und „Frühere Stände“ wurden wie oben blind zurückübersetzt. Eingearbeitet:

- Niederländisch: „vóór“ mit Akzent, ohne ihn liest sich „voor een import“ auch als „für einen Import“.
- Französisch und Italienisch: Der Knopf heißt „Annuler la modification“ bzw. „Annulla modifica“, weil „Annuler“ und
  „Annulla“ allein in Dialogen „Abbrechen“ bedeuten.
- Mehrzahlformen für den Hinweis mit der Zahl der Stände und für die Meldung über gelöschte Gruppen (eine oder mehrere).
- Glattere Sätze in Japanisch, Koreanisch, Polnisch und Türkisch; „hace referencia a“ / „fa riferimento a“ /
  „faz referência a“ statt „erwähnt“.

## Greift nie (0.11, A6)

Die drei neuen Texte wurden blind zurückübersetzt. Eingearbeitet: Französisch „est placée avant“ statt „passe avant“
(las sich als Vorrang statt als Platz in der Liste), in Italienisch, Polnisch und Türkisch ebenso der Platz in der Liste
statt „früher“; in Japanisch und Koreanisch die Überschrift der Importvorschau ohne „nicht mehr“.

## Klicktest rc.2

Neu: das Wort auf der Leiste nach der Entwarnung (`bar_label_all_clear`), ein Hinweis bei veraltetem „Rückgängig“ und
Löschrückfragen mit Namen. Blind zurückübersetzt. Auf der Leiste steht das Wort allein, deshalb dort ausdrücklich
„Alarm“: Japanisch „警報解除“, Polnisch „Odwołanie alarmu“, Portugiesisch „Alarme encerrado“ (das Glossarwort allein las
sich als „aufgehoben“, „Absage“ bzw. „geschlossen“).

## Eingangsprotokoll (0.12, B1)

55 neue Texte, blind zurückübersetzt. Eingearbeitet:

- „Verworfen“ (keine Regel, nichts angezeigt) und „Abgelehnt“ (Token oder Daten ungültig) müssen klar verschieden sein:
  Niederländisch „genegeerd“ statt „verworpen“, Türkisch „yok sayıldı“, beide passend zur Einstellung *Ignorieren*.
- Spanisch, Französisch und Portugiesisch: Titel „Registro de recepción“ / „Journal de réception“ / „Registro de
  recebimento“, weil „entrada“/„entrée“ zugleich „Eintrag“ heißt („Einträge des Eintragsprotokolls“).
- Spanisch und Portugiesisch: „…, mensaje publicado“ / „mensagem publicada“, sonst las es sich, als würde die Regel
  veröffentlicht.
- Japanisch: „behoben“ als 解決済み wie im Glossar, nicht 復旧済み („wiederhergestellt“).
- Eine erholte Monitoring-Meldung heißt überall „behoben“, nicht „Entwarnung“ (die gehört dem stillen Alarm).
