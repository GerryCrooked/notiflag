//! The "AI template" for rules: a ZIP with the JSON schema of the import file, an example, a
//! prompt to paste into an AI assistant and a note on data protection. For firms that let an AI
//! prepare their rules, for instance from a list of their Entra ID groups.
//!
//! The schemas are built here from the limits the import checks with, so the two cannot drift
//! apart. `docs/schemas` holds a copy that a test keeps equal to them.

use crate::alarm::{FALLBACKS, MAX_STEPS, MAX_STEP_MINUTES};
use crate::rulesets::{
    Alarm, Kind, Monitoring, MAX_ID, MAX_MESSAGE, MAX_NAME, MAX_PATTERN, MAX_RULES, MAX_TAGS, MAX_TAG_LEN, MAX_TITLE,
};
use crate::{actor, internal, store, zip, App, HttpError, MAX_TARGETS, MAX_TARGET_VALUE, SEVERITIES, TARGET_KINDS};
use axum::{
    extract::{Query, State},
    http::{header, HeaderMap},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use serde_json::{json, Value};
use tracing::info;

/// Where the published copy of a schema lives (its `$id`).
const SCHEMA_BASE: &str = "https://raw.githubusercontent.com/GerryCrooked/notiflag/main/docs/schemas/";

/// The language of the texts in the package: German or English.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lang {
    De,
    En,
}

impl Lang {
    pub fn of(code: &str) -> Self {
        if code.trim().to_ascii_lowercase().starts_with("de") {
            Lang::De
        } else {
            Lang::En
        }
    }
}

/// What the template of a kind of rules holds besides the schema.
pub trait Template: Kind {
    fn schema() -> Value;
    /// Prompt, read-me and example, in this language.
    fn texts(lang: Lang) -> (&'static str, &'static str, &'static str);
}

/// The folder of a rule: levels separated by `/`.
fn folder() -> Value {
    use crate::tree::{MAX_DEPTH, MAX_FOLDER_NAME};
    json!({
        "type": "string",
        "maxLength": MAX_DEPTH * (MAX_FOLDER_NAME + 1),
        "description": format!("Optional folder, levels separated by / (\"Site North/IT\"), at most {MAX_DEPTH} levels of at most {MAX_FOLDER_NAME} characters. Left out or \"\": no folder. The rules of a folder always stand together: a rule that names a folder joins it at its end. When an import updates rules (sync), a rule whose entry leaves the field out stays in its folder.")
    })
}

fn tags() -> Value {
    json!({
        "type": "array", "maxItems": MAX_TAGS,
        "items": { "type": "string", "pattern": format!("^[a-z0-9._-]{{1,{MAX_TAG_LEN}}}$") },
        "description": "Keywords to find rules again (filter tag:keyword)."
    })
}

/// `kind:value` with one of the kinds this server knows itself.
fn target() -> Value {
    let longest = TARGET_KINDS.iter().map(|k| k.len()).max().unwrap_or(0);
    json!({
        "type": "string",
        "pattern": format!("^({}):.+$", TARGET_KINDS.join("|")),
        "maxLength": longest + 1 + MAX_TARGET_VALUE
    })
}

/// `value` with one more field.
fn with(mut value: Value, key: &str, text: &str) -> Value {
    value[key] = json!(text);
    value
}

fn file<K: Kind>(title: &str, description: &str, defs: Value) -> Value {
    let (kind, version) = (K::FORMAT, K::VERSION);
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": format!("{SCHEMA_BASE}{kind}.v{version}.schema.json"),
        "title": format!("{title} (export/import file, version {version})"),
        "description": description,
        "type": "object",
        "required": ["rules"],
        "properties": {
            "format": { "const": kind },
            "version": { "const": version },
            "exported_at": { "type": "string", "description": "Informative, ignored on import." },
            "exported_by": { "type": "string", "description": "Informative, ignored on import." },
            "names": {
                "type": "object",
                "description": "Display names of Entra ID recipients (\"entra-group:<guid>\": \"HR\"). Informative, ignored on import: only the GUID counts.",
                "additionalProperties": { "type": "string" }
            },
            "rules": { "type": "array", "maxItems": MAX_RULES, "items": { "$ref": "#/$defs/rule" } }
        },
        "$defs": defs
    })
}

impl Template for Alarm {
    fn schema() -> Value {
        let targets = |description: &str| json!({ "$ref": "#/$defs/targets", "description": description });
        file::<Alarm>(
            "Notiflag: rules of the silent alarm",
            "Rules are tried from top to bottom; the first switched-on rule whose sources fit whoever raises the alarm decides recipients, escalation, fallback and texts. Without a match the standard settings apply. Notiflag also accepts the bare list of rules instead of this object.",
            json!({
                "target": with(target(), "description", "kind:value. host:<computer or pattern with * and ?>, user:<sAMAccountName>, group:<AD group DN>, ou:<OU DN>, team:<notification group name>, entra-group:<object ID>, entra-user:<object ID>. AD kinds need AD_ENABLED=yes, Entra kinds ENTRA_ENABLED=yes."),
                "targets": { "type": "array", "maxItems": MAX_TARGETS, "items": { "$ref": "#/$defs/target" } },
                "step": {
                    "type": "object",
                    "required": ["minutes"],
                    "properties": {
                        "minutes": { "type": "integer", "minimum": 1, "maximum": MAX_STEP_MINUTES, "description": "Minutes after the alarm while nobody takes care of it." },
                        "all": { "type": "boolean", "default": false, "description": "true: to every computer; targets are then ignored." },
                        "targets": { "$ref": "#/$defs/targets" }
                    },
                    "additionalProperties": false
                },
                "rule": {
                    "type": "object",
                    "required": ["name", "enabled", "sources"],
                    "properties": {
                        "id": { "type": "string", "maxLength": MAX_ID, "description": "Optional. Kept when the import replaces all rules; new rules get a new one." },
                        "name": { "type": "string", "minLength": 1, "maxLength": MAX_NAME, "description": "Unique among the rules, case-insensitive." },
                        "enabled": { "type": "boolean", "description": "Left out, the rule is switched OFF." },
                        "folder": folder(),
                        "tags": tags(),
                        "sources": {
                            "type": "array", "minItems": 1, "maxItems": MAX_TARGETS, "items": { "$ref": "#/$defs/target" },
                            "description": "Who raises the alarm. One match is enough. Recommended: user groups (computer names do not help on terminal servers)."
                        },
                        "targets": targets("Who sees the alarm. Empty = every computer."),
                        "escalation": {
                            "oneOf": [{ "type": "null" }, { "type": "array", "maxItems": MAX_STEPS, "items": { "$ref": "#/$defs/step" } }],
                            "description": "null or left out = as in the standard settings; [] = no escalation."
                        },
                        "fallback": {
                            "enum": [null, FALLBACKS[0], FALLBACKS[1], FALLBACKS[2]],
                            "description": "If none of the recipients is online. null = as in the standard settings."
                        },
                        "fallback_targets": targets("Needed when fallback is \"targets\"."),
                        "title": { "type": ["string", "null"], "maxLength": MAX_TITLE, "description": "null = text of the standard settings. Placeholders {user} {computer}." },
                        "message": { "type": ["string", "null"], "maxLength": MAX_MESSAGE, "description": "null = text of the standard settings. Placeholders {user} {computer}." }
                    },
                    "additionalProperties": false
                }
            }),
        )
    }
    fn texts(lang: Lang) -> (&'static str, &'static str, &'static str) {
        match lang {
            Lang::De => (
                include_str!("ai_template/prompt-alarm.de.md"),
                include_str!("ai_template/readme-alarm.de.md"),
                include_str!("ai_template/example-alarm.de.json"),
            ),
            Lang::En => (
                include_str!("ai_template/prompt-alarm.en.md"),
                include_str!("ai_template/readme-alarm.en.md"),
                include_str!("ai_template/example-alarm.en.json"),
            ),
        }
    }
}

impl Template for Monitoring {
    fn schema() -> Value {
        let mut severities = vec![json!("")];
        severities.extend(SEVERITIES.iter().map(|s| json!(s)));
        file::<Monitoring>(
            "Notiflag: rules for monitoring events",
            "Rules are tried from top to bottom for every event; the first whose pattern fits, and which is for all integrations or for the one the event came from, decides title, message, severity and recipients, and the message is published without approval. Notiflag also accepts the bare list of rules instead of this object.",
            json!({
                "rule": {
                    "type": "object",
                    "required": ["pattern", "title"],
                    "properties": {
                        "id": { "type": "string", "maxLength": MAX_ID, "description": "Optional. Kept when the import replaces all rules." },
                        "name": { "type": "string", "maxLength": MAX_NAME, "description": "Optional: what the rule is called in the web UI. Left out or \"\": it goes by its title. Need not be unique. When an import updates rules (sync), a rule whose entry leaves the field out keeps its name." },
                        "source": { "type": "string", "maxLength": MAX_NAME, "description": "Optional: the name of the one integration (source) the rule is for, as shown on the page Monitoring, case-insensitive. It must exist. Left out or \"\": all integrations." },
                        "pattern": {
                            "type": "string", "minLength": 1, "maxLength": MAX_PATTERN,
                            "description": "Wildcards * (any text, also across /) and ? (one character), case-insensitive. Compared with \"host/service\", the event key and its title; it must match the whole text."
                        },
                        "title": { "type": "string", "minLength": 1, "maxLength": MAX_TITLE, "description": "What users read. Placeholders {host} {service} {title} {message}." },
                        "message": { "type": "string", "maxLength": MAX_MESSAGE, "default": "" },
                        "enabled": { "type": "boolean", "default": true, "description": "Left out, the rule is switched on." },
                        "folder": folder(),
                        "severity": { "enum": severities, "default": "", "description": "\"\" = as reported by the monitoring." },
                        "targets": {
                            "type": "array", "maxItems": MAX_TARGETS,
                            "items": target(),
                            "description": "Who sees the message. Empty = every computer."
                        },
                        "tags": tags()
                    },
                    "additionalProperties": false
                }
            }),
        )
    }
    fn texts(lang: Lang) -> (&'static str, &'static str, &'static str) {
        match lang {
            Lang::De => (
                include_str!("ai_template/prompt-monitoring.de.md"),
                include_str!("ai_template/readme-monitoring.de.md"),
                include_str!("ai_template/example-monitoring.de.json"),
            ),
            Lang::En => (
                include_str!("ai_template/prompt-monitoring.en.md"),
                include_str!("ai_template/readme-monitoring.en.md"),
                include_str!("ai_template/example-monitoring.en.json"),
            ),
        }
    }
}

/// The schema as published in `docs/schemas`.
pub fn schema_text<K: Template>() -> String {
    serde_json::to_string_pretty(&K::schema()).unwrap_or_default() + "\n"
}

/// Notification groups named in the prompt at most: enough for any real firm, small for the AI.
const MAX_TEAMS_NAMED: usize = 300;

/// What the prompt says about this server: the kinds of recipients that are switched on and
/// the names of the notification groups. Nothing about people.
pub fn server_part(lang: Lang, ad: bool, entra: bool, teams: &[String]) -> String {
    let mut kinds = vec!["host"];
    if !teams.is_empty() {
        kinds.push("team");
    }
    if entra {
        kinds.extend(["entra-group", "entra-user"]);
    }
    if ad {
        kinds.extend(["group", "ou", "user"]);
    }
    let kinds = kinds.iter().map(|k| format!("`{k}:`")).collect::<Vec<_>>().join(", ");
    let named: Vec<String> = teams.iter().take(MAX_TEAMS_NAMED).map(|t| format!("- `team:{t}`")).collect();
    let more = teams.len().saturating_sub(MAX_TEAMS_NAMED);
    let (allowed, groups, none, rest, off) = match lang {
        Lang::De => (
            "Erlaubte Arten",
            "Benachrichtigungsgruppen (Schreibweise genau so)",
            "Es gibt keine Benachrichtigungsgruppen. Verwende `team:` nicht.",
            "weitere, hier nicht aufgeführt",
            "Ausgeschaltet, nicht verwenden",
        ),
        Lang::En => (
            "Allowed kinds",
            "Notification groups (spell them exactly like this)",
            "There are no notification groups. Do not use `team:`.",
            "more, not listed here",
            "Switched off, do not use",
        ),
    };
    let mut off_kinds = Vec::new();
    if !entra {
        off_kinds.extend(["entra-group:", "entra-user:"]);
    }
    if !ad {
        off_kinds.extend(["group:", "ou:", "user:"]);
    }
    let mut out = format!("- {allowed}: {kinds}\n");
    if !off_kinds.is_empty() {
        let list = off_kinds.iter().map(|k| format!("`{k}`")).collect::<Vec<_>>().join(", ");
        out += &format!("- {off}: {list}\n");
    }
    if teams.is_empty() {
        out += &format!("- {none}\n");
    } else {
        out += &format!("\n{groups}:\n\n{}\n", named.join("\n"));
        if more > 0 {
            out += &format!("- … {more} {rest}\n");
        }
    }
    out
}

/// For the monitoring rules: the sources that rules can be for, by name.
pub fn sources_part(lang: Lang, names: &[String]) -> String {
    let (title, none, rest) = match lang {
        Lang::De => (
            "Quellen für `source` (Schreibweise genau so)",
            "Es gibt noch keine Quellen. Lass `source` weg.",
            "weitere, hier nicht aufgeführt",
        ),
        Lang::En => (
            "Sources for `source` (spell them exactly like this)",
            "There are no sources yet. Leave `source` out.",
            "more, not listed here",
        ),
    };
    if names.is_empty() {
        return format!("- {none}\n");
    }
    let mut out = format!("\n{title}:\n\n");
    for name in names.iter().take(MAX_TEAMS_NAMED) {
        out += &format!("- `{name}`\n");
    }
    if names.len() > MAX_TEAMS_NAMED {
        out += &format!("- … {} {rest}\n", names.len() - MAX_TEAMS_NAMED);
    }
    out
}

/// The prompt with the limits and this server filled in.
pub fn prompt(text: &str, server: &str) -> String {
    text.replace("{max_name}", &MAX_NAME.to_string())
        .replace("{max_title}", &MAX_TITLE.to_string())
        .replace("{max_rules}", &MAX_RULES.to_string())
        .replace("{server}", server.trim_end())
}

/// The files of the package, by name.
pub fn package<K: Template>(lang: Lang, server: &str) -> Vec<(String, Vec<u8>)> {
    let (prompt_text, readme, example) = K::texts(lang);
    let (readme_name, example_name) = match lang {
        Lang::De => ("LIESMICH.md", "beispiel.json"),
        Lang::En => ("README.md", "example.json"),
    };
    vec![
        (readme_name.into(), readme.as_bytes().to_vec()),
        ("prompt.md".into(), prompt(prompt_text, server).into_bytes()),
        (format!("{}.v{}.schema.json", K::FORMAT, K::VERSION), schema_text::<K>().into_bytes()),
        (example_name.into(), example.as_bytes().to_vec()),
    ]
}

#[derive(Deserialize)]
pub struct TemplateQuery {
    #[serde(default)]
    lang: String,
}

/// GET {rules}/ai-template?lang=de: the package as a ZIP.
pub async fn download<K: Template>(
    State(app): State<App>,
    headers: HeaderMap,
    Query(q): Query<TemplateQuery>,
) -> Result<Response, HttpError> {
    let by = actor(&app, &headers)?;
    let lang = Lang::of(&q.lang);
    let teams: Vec<String> = app.teams.read().unwrap().iter().map(|t| t.name.clone()).collect();
    let mut server = server_part(lang, app.cfg.ad.is_some(), app.cfg.entra.is_some(), &teams);
    if K::NAME == Monitoring::NAME {
        let all = { store::integrations(&app.db.lock().unwrap()) }.map_err(internal)?;
        server += &sources_part(lang, &all.into_iter().map(|i| i.name).collect::<Vec<_>>());
    }
    let files = package::<K>(lang, &server);
    let parts: Vec<(&str, &[u8])> = files.iter().map(|(n, d)| (n.as_str(), d.as_slice())).collect();
    let name = match lang {
        Lang::De => format!("{}-ki-vorlage.zip", K::FILE),
        Lang::En => format!("{}-ai-template.zip", K::FILE),
    };
    info!(by = %by, kind = K::LABEL, "AI template downloaded");
    Ok((
        [
            (header::CONTENT_TYPE, "application/zip".to_string()),
            (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{name}\"")),
        ],
        zip::archive(&parts),
    )
        .into_response())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rulesets::{read_file, tidy_for_template};

    fn repo_schema(kind: &str, version: u64) -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../docs/schemas/{kind}.v{version}.schema.json"))
    }

    /// docs/schemas is the published copy: it must be what the server checks with.
    /// After a change of a limit: NOTIFLAG_WRITE_SCHEMAS=1 cargo test schemas_in_docs
    #[test]
    fn schemas_in_docs_are_the_ones_the_import_checks_with() {
        for (kind, version, text) in [
            (Alarm::FORMAT, Alarm::VERSION, schema_text::<Alarm>()),
            (Monitoring::FORMAT, Monitoring::VERSION, schema_text::<Monitoring>()),
        ] {
            let path = repo_schema(kind, version);
            if std::env::var_os("NOTIFLAG_WRITE_SCHEMAS").is_some() {
                std::fs::write(&path, &text).unwrap();
            }
            let published: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
            let built: Value = serde_json::from_str(&text).unwrap();
            assert_eq!(published, built, "{} differs, see the comment of this test", path.display());
        }
    }

    fn check<K: Template>() {
        let schema = K::schema();
        let validator = jsonschema::validator_for(&schema).expect("schema is valid");
        for lang in [Lang::De, Lang::En] {
            let example: Value = serde_json::from_str(K::texts(lang).2).expect("example is JSON");
            let errors: Vec<String> =
                validator.iter_errors(&example).map(|e| format!("{} at {}", e, e.instance_path())).collect();
            assert!(errors.is_empty(), "{:?} {lang:?}: {errors:?}", K::NAME);
            let rules = read_file::<K>(&example).expect("file is read");
            assert!(rules.len() >= 3, "a few typical rules");
            let mut rules: Vec<K::R> = rules.into_iter().map(|r| r.expect("rule is read")).collect();
            let problems = tidy_for_template::<K>(&mut rules);
            assert!(problems.is_empty(), "{lang:?}: {problems:?}");
        }
    }

    #[test]
    fn examples_fit_the_schema_and_the_import() {
        check::<Alarm>();
        check::<Monitoring>();
    }

    /// Schema and checks say the same: what the schema refuses, the import refuses too.
    #[test]
    fn schema_refuses_what_the_import_refuses() {
        let validator = jsonschema::validator_for(&Alarm::schema()).unwrap();
        let long = "x".repeat(MAX_NAME + 1);
        let bad = [
            json!({"rules": [{"name": long, "enabled": true, "sources": ["host:A"]}]}),
            json!({"rules": [{"name": "a", "enabled": true, "sources": []}]}),
            json!({"rules": [{"name": "a", "enabled": true, "sources": ["printer:A"]}]}),
            json!({"rules": [{"name": "a", "enabled": true, "sources": ["host:A"], "escalation": [{"minutes": MAX_STEP_MINUTES + 1, "all": true}]}]}),
            json!({"rules": [{"name": "a", "enabled": true, "sources": ["host:A"], "fallback": "never"}]}),
            json!({"rules": [{"name": "a", "enabled": true, "sources": ["host:A"], "tags": ["Groß"]}]}),
            json!({"rules": [{"name": "a", "enabled": true, "sources": ["host:A"], "colour": "red"}]}),
        ];
        for file in bad {
            assert!(!validator.is_valid(&file), "{file}");
        }
        let monitoring = jsonschema::validator_for(&Monitoring::schema()).unwrap();
        assert!(!monitoring.is_valid(&json!({"rules": [{"pattern": "*", "title": "t", "severity": "critical"}]})));
        assert!(monitoring.is_valid(&json!({"rules": [{"pattern": "*", "title": "t", "severity": ""}]})));
    }

    #[test]
    fn prompt_names_only_what_is_switched_on() {
        let plain = server_part(Lang::En, false, false, &[]);
        assert!(plain.contains("`host:`") && plain.contains("Do not use `team:`") && plain.contains("`entra-group:`"));
        let full = server_part(Lang::De, true, true, &["EDV".into(), "Bauamt".into()]);
        assert!(full.contains("`team:EDV`") && full.contains("`entra-group:`") && full.contains("`ou:`"));
        assert!(!full.contains("Ausgeschaltet"));
        for (text, _, _) in
            [Alarm::texts(Lang::De), Alarm::texts(Lang::En), Monitoring::texts(Lang::De), Monitoring::texts(Lang::En)]
        {
            let filled = prompt(text, &full);
            assert!(filled.contains("`team:EDV`"), "the prompt shows the server part");
            assert!(!filled.contains("{server}") && !filled.contains("{max_"), "every placeholder is filled");
        }
        let many: Vec<String> = (0..MAX_TEAMS_NAMED + 5).map(|n| format!("T{n}")).collect();
        assert!(server_part(Lang::En, false, false, &many).contains("… 5 more"));
    }

    #[test]
    fn package_holds_four_files() {
        let files = package::<Alarm>(Lang::De, "- x");
        let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["LIESMICH.md", "prompt.md", "notiflag-alarm-rules.v1.schema.json", "beispiel.json"]);
        let files = package::<Monitoring>(Lang::of("en-US"), "- x");
        assert_eq!(files[3].0, "example.json");
        assert_eq!(files[2].0, "notiflag-monitoring-rules.v2.schema.json");
    }
}
