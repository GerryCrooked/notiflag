//! Texts of the web UI and of the desktops in several languages.
//!
//! Built-in languages are compiled in. JSON files in `LOCALES_DIR` (`<code>.json`) add a
//! language or replace single texts of a built-in one. A text missing in a language falls back
//! to English, so a half-done translation never shows empty buttons.
//!
//! An add-on (see `Extension::locales`) brings its own language files; their texts are merged
//! into the built-in languages, so uploads, downloads and the English fallback cover them too.
//!
//! A language file is a flat JSON object `"key": "text"` plus an optional `_meta` object:
//! `{"_meta": {"code": "sv", "name": "Svenska", "author": "…", "reviewed": false}, "save": "Spara", …}`.
//!
//! A text with a number may instead hold the plural forms of the language (CLDR categories, as
//! `Intl.PluralRules` names them), `other` required: `"rules_deleted": {"one": "{count} regel
//! raderad.", "other": "{count} regler raderade."}`. A plain string serves every number, so files
//! written before plural forms existed keep working.

use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use tracing::warn;

/// Built-in languages: (code, file). Codes are lower case BCP 47 tags.
pub const BUILTIN: &[(&str, &str)] = &[
    ("en", include_str!("../locales/en.json")),
    ("de", include_str!("../locales/de.json")),
    ("es", include_str!("../locales/es.json")),
    ("fr", include_str!("../locales/fr.json")),
    ("it", include_str!("../locales/it.json")),
    ("ja", include_str!("../locales/ja.json")),
    ("ko", include_str!("../locales/ko.json")),
    ("nl", include_str!("../locales/nl.json")),
    ("pl", include_str!("../locales/pl.json")),
    ("pt-br", include_str!("../locales/pt-br.json")),
    ("tr", include_str!("../locales/tr.json")),
    ("zh-hans", include_str!("../locales/zh-hans.json")),
];

/// Largest language file accepted.
pub const MAX_FILE: usize = 256 * 1024;
const MAX_TEXT: usize = 4000;

pub type Texts = Map<String, Value>;

/// Plural categories a text may hold, in the order of CLDR.
pub const PLURAL: &[&str] = &["zero", "one", "two", "few", "many", "other"];

/// All forms of a text: the string itself, or every plural form. None if it is neither.
pub fn forms(v: &Value) -> Option<Vec<&str>> {
    match v {
        Value::String(s) => Some(vec![s.as_str()]),
        Value::Object(o) if o.contains_key("other") => {
            o.iter().map(|(k, v)| if PLURAL.contains(&k.as_str()) { v.as_str() } else { None }).collect()
        }
        _ => None,
    }
}

/// The text to use without a number: the string, or its `other` form.
pub fn plain(v: &Value) -> Option<&str> {
    match v {
        Value::Object(o) => o.get("other").and_then(Value::as_str),
        v => v.as_str(),
    }
}

/// A language code: lower case letters, digits and dashes, like `fr` or `pt-br`.
pub fn valid_code(s: &str) -> bool {
    (2..=16).contains(&s.len())
        && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !s.starts_with('-')
        && !s.ends_with('-')
}

fn valid_key(k: &str) -> bool {
    (1..=64).contains(&k.len()) && k.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

static EXTRA: std::sync::OnceLock<&'static [(&'static str, &'static str)]> = std::sync::OnceLock::new();

/// Adds an add-on's built-in language files (code, file), English among them. Must be called
/// before any text is used; later calls are ignored.
pub fn add_builtin(files: &'static [(&'static str, &'static str)]) {
    if EXTRA.set(files).is_err() {
        warn!("add-on language files registered twice; ignored");
    }
}

/// Built-in language files of the core and the add-on, the core's English first.
fn builtin() -> impl Iterator<Item = &'static (&'static str, &'static str)> {
    BUILTIN.iter().chain(EXTRA.get().copied().unwrap_or(&[]).iter())
}

fn english() -> &'static Texts {
    static EN: std::sync::OnceLock<Texts> = std::sync::OnceLock::new();
    EN.get_or_init(|| {
        let mut en = Texts::new();
        for (code, body) in builtin().filter(|(code, _)| *code == "en") {
            let texts = parse(body).unwrap_or_else(|e| panic!("built-in {code}.json: {e}"));
            for (k, v) in texts {
                if k != "_meta" {
                    en.entry(k).or_insert(v);
                }
            }
        }
        en
    })
}

/// Checks an add-on's language files like the core's own: every language has exactly the
/// English texts, with the same placeholders, none empty. For the add-on's tests.
pub fn check_builtin(files: &[(&str, &str)]) -> Vec<String> {
    let keys = |body: &str| -> Result<Vec<String>, String> {
        Ok(parse(body)?.keys().filter(|k| *k != "_meta").cloned().collect())
    };
    let Some(en) = files.iter().find(|(c, _)| *c == "en").map(|(_, b)| keys(b)) else {
        return vec!["no en file".into()];
    };
    let en = match en {
        Ok(en) => en,
        Err(e) => return vec![format!("en: {e}")],
    };
    let core = parse(BUILTIN[0].1).expect("built-in en.json");
    let mut problems = Vec::new();
    for k in en.iter().filter(|k| core.contains_key(*k)) {
        problems.push(format!("en: {k} is a core text"));
    }
    let english = parse(files.iter().find(|(c, _)| *c == "en").unwrap().1).unwrap();
    for (code, body) in files {
        let texts = match parse(body) {
            Ok(t) => t,
            Err(e) => {
                problems.push(format!("{code}: {e}"));
                continue;
            }
        };
        if !valid_code(code) {
            problems.push(format!("{code}: invalid code"));
        }
        for k in en.iter().filter(|k| !texts.contains_key(*k)) {
            problems.push(format!("{code}: {k} missing"));
        }
        for (k, v) in &texts {
            if k == "_meta" {
                continue;
            }
            let Some(theirs) = english.get(k) else {
                problems.push(format!("{code}: {k} unknown"));
                continue;
            };
            if forms(v).unwrap_or_default().iter().any(|f| f.trim().is_empty()) {
                problems.push(format!("{code}: {k} is empty"));
            }
            if value_placeholders(v) != value_placeholders(theirs) {
                problems.push(format!("{code}: {k} placeholders differ"));
            }
        }
    }
    problems
}

/// The English text of `key`, for messages the server writes itself (API errors).
/// Unknown keys come back as they are, so a typo shows up instead of an empty text.
pub fn en(key: &str) -> String {
    english().get(key).and_then(plain).unwrap_or(key).to_string()
}

/// Checks a language file. Keys English does not know are dropped (they may come from a
/// newer version), anything that is not a string is refused.
pub fn parse(body: &str) -> Result<Texts, String> {
    if body.len() > MAX_FILE {
        return Err(format!("larger than {} KB", MAX_FILE / 1024));
    }
    let Value::Object(raw) = serde_json::from_str::<Value>(body).map_err(|e| format!("not valid JSON: {e}"))? else {
        return Err("not a JSON object".into());
    };
    let mut out = Texts::new();
    for (key, value) in raw {
        if key == "_meta" {
            let Value::Object(m) = value else { return Err("_meta must be an object".into()) };
            let mut meta = Map::new();
            for (k, v) in m {
                match (k.as_str(), &v) {
                    ("code" | "name" | "author" | "version", Value::String(s)) => {
                        meta.insert(k, json!(s.chars().filter(|c| !c.is_control()).take(80).collect::<String>()));
                    }
                    ("reviewed", Value::Bool(_)) => {
                        meta.insert(k, v);
                    }
                    _ => {}
                }
            }
            out.insert(key, Value::Object(meta));
            continue;
        }
        if !valid_key(&key) {
            return Err(format!("invalid key {key:?}"));
        }
        let Some(texts) = forms(&value) else {
            return Err(format!("{key}: text must be a string or plural forms with \"other\""));
        };
        if texts.iter().any(|t| t.chars().count() > MAX_TEXT) {
            return Err(format!("{key}: text longer than {MAX_TEXT} characters"));
        }
        out.insert(key, value);
    }
    Ok(out)
}

/// `{user}`, `{computer}` … used in `text`.
fn placeholders(text: &str) -> Vec<&str> {
    let mut found: Vec<&str> =
        text.match_indices('{').filter_map(|(i, _)| text[i..].find('}').map(|j| &text[i..=i + j])).collect();
    found.sort_unstable();
    found.dedup();
    found
}

/// Placeholders of a text, over all its plural forms: one form may leave out the number
/// ("Eine Regel"), as long as the forms together use what English uses.
fn value_placeholders(v: &Value) -> Vec<&str> {
    let mut all: Vec<&str> = forms(v).unwrap_or_default().into_iter().flat_map(placeholders).collect();
    all.sort_unstable();
    all.dedup();
    all
}

/// Texts whose placeholders differ from English: such a text would show `{user}` literally or
/// lose the name. Reported on upload, not refused.
pub fn placeholder_problems(texts: &Texts) -> Vec<String> {
    texts
        .iter()
        .filter_map(|(k, v)| {
            let theirs = english().get(k)?;
            (k != "_meta" && value_placeholders(v) != value_placeholders(theirs)).then(|| k.clone())
        })
        .collect()
}

#[derive(Clone)]
struct Language {
    texts: Arc<Texts>,
    builtin: bool,
    /// A file in LOCALES_DIR adds or changes texts.
    custom: bool,
    /// English texts this language has no own text for.
    missing: usize,
}

static GLOBAL: std::sync::OnceLock<Locales> = std::sync::OnceLock::new();

/// Loads the languages once at start, with the folder for own files.
pub fn init(dir: &str) {
    if GLOBAL.set(Locales::new(dir)).is_err() {
        locales().reload();
    }
}

/// The languages of this server; only the built-in ones before [`init`] (tests).
pub fn locales() -> &'static Locales {
    GLOBAL.get_or_init(|| Locales::new(""))
}

/// One text of the server language, English where the language has none.
pub fn text(language: &str, key: &str) -> String {
    locales().text(language, key)
}

/// `own` unless empty, else the standard text in the server language.
pub fn or_standard(own: &str, language: &str, key: &str) -> String {
    if own.trim().is_empty() {
        text(language, key)
    } else {
        own.to_string()
    }
}

/// All languages, merged and ready to serve.
pub struct Locales {
    dir: PathBuf,
    all: RwLock<BTreeMap<String, Language>>,
}

impl Locales {
    pub fn new(dir: &str) -> Self {
        let me = Self { dir: PathBuf::from(dir), all: RwLock::new(BTreeMap::new()) };
        me.reload();
        me
    }

    fn file(&self, code: &str) -> PathBuf {
        self.dir.join(format!("{code}.json"))
    }

    /// Reads the built-in languages and the folder again.
    pub fn reload(&self) {
        let mut sources: BTreeMap<String, (Option<Texts>, Option<Texts>)> = BTreeMap::new();
        for (code, body) in builtin() {
            let texts = parse(body).expect("built-in language file");
            let slot = sources.entry(code.to_string()).or_default();
            match &mut slot.0 {
                // The add-on's texts join the core's of the same language.
                Some(have) => have.extend(texts.into_iter().filter(|(k, _)| k != "_meta")),
                None => slot.0 = Some(texts),
            }
        }
        if let Some(entries) = (!self.dir.as_os_str().is_empty()).then(|| std::fs::read_dir(&self.dir).ok()).flatten() {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let Some(code) = name.to_str().and_then(|n| n.strip_suffix(".json")).map(str::to_ascii_lowercase)
                else {
                    continue;
                };
                if !valid_code(&code) {
                    continue;
                }
                match std::fs::read_to_string(entry.path()).map_err(|e| e.to_string()).and_then(|b| parse(&b)) {
                    Ok(texts) => sources.entry(code).or_default().1 = Some(texts),
                    Err(e) => warn!("language file {}: {e}; ignored", entry.path().display()),
                }
            }
        }
        let en = english().clone();
        let mut all = BTreeMap::new();
        for (code, (builtin, custom)) in sources {
            let mut texts = en.clone();
            texts.remove("_meta");
            for layer in [&builtin, &custom].into_iter().flatten() {
                for (k, v) in layer {
                    if k == "_meta" {
                        let meta = texts.entry("_meta").or_insert_with(|| json!({}));
                        if let (Some(meta), Some(add)) = (meta.as_object_mut(), v.as_object()) {
                            meta.extend(add.clone());
                        }
                    } else if english().contains_key(k) {
                        texts.insert(k.clone(), v.clone());
                    }
                }
            }
            let meta = texts.entry("_meta").or_insert_with(|| json!({}));
            meta["code"] = json!(code);
            if meta.get("name").and_then(Value::as_str).is_none_or(str::is_empty) {
                meta["name"] = json!(code);
            }
            let own = |k: &String| [&builtin, &custom].into_iter().flatten().any(|layer| layer.contains_key(k));
            let missing = english().keys().filter(|k| *k != "_meta" && !own(k)).count();
            all.insert(
                code,
                Language { texts: Arc::new(texts), builtin: builtin.is_some(), custom: custom.is_some(), missing },
            );
        }
        *self.all.write().unwrap() = all;
    }

    /// All texts of a language, English where it has none.
    pub fn get(&self, code: &str) -> Option<Arc<Texts>> {
        self.all.read().unwrap().get(code).map(|l| l.texts.clone())
    }

    pub fn has(&self, code: &str) -> bool {
        self.all.read().unwrap().contains_key(code)
    }

    /// One text in `code`; English if the language is unknown.
    pub fn text(&self, code: &str, key: &str) -> String {
        self.get(code).and_then(|t| t.get(key).and_then(plain).map(str::to_owned)).unwrap_or_else(|| en(key))
    }

    /// For the language menu: code and own name.
    pub fn menu(&self) -> Vec<Value> {
        self.all
            .read()
            .unwrap()
            .iter()
            .map(|(code, l)| json!({"code": code, "name": l.texts["_meta"]["name"]}))
            .collect()
    }

    /// For the admin page: every language with where it comes from and how complete it is.
    pub fn overview(&self) -> Vec<Value> {
        let en_keys: Vec<&String> = english().keys().filter(|k| *k != "_meta").collect();
        let all = self.all.read().unwrap();
        all.iter()
            .map(|(code, l)| {
                let english_left = if code == "en" { 0 } else { l.missing };
                let meta = &l.texts["_meta"];
                json!({
                    "code": code, "name": meta["name"], "author": meta.get("author"),
                    "reviewed": meta.get("reviewed").and_then(Value::as_bool).unwrap_or(!l.builtin || code == "en" || code == "de"),
                    "builtin": l.builtin, "custom": l.custom,
                    "texts": en_keys.len(), "english_left": english_left,
                })
            })
            .collect()
    }

    /// Stores an uploaded language file and loads it. Returns the code and keys with odd placeholders.
    pub fn save(&self, code: &str, body: &str) -> Result<(String, Vec<String>), String> {
        let texts = parse(body)?;
        let code = code.trim().to_ascii_lowercase();
        if !valid_code(&code) {
            return Err("language code must look like fr or pt-br".into());
        }
        if texts.keys().all(|k| k == "_meta") {
            return Err("the file contains no texts".into());
        }
        let problems = placeholder_problems(&texts);
        std::fs::create_dir_all(&self.dir).map_err(|e| format!("{}: {e}", self.dir.display()))?;
        let path = self.file(&code);
        let tmp = path.with_extension("json.tmp");
        let pretty = serde_json::to_string_pretty(&Value::Object(texts)).unwrap_or_default();
        std::fs::write(&tmp, pretty)
            .and_then(|_| std::fs::rename(&tmp, &path))
            .map_err(|e| format!("{}: {e}", path.display()))?;
        self.reload();
        Ok((code, problems))
    }

    /// Removes the file of a language. A built-in language stays, with its own texts again.
    pub fn remove(&self, code: &str) -> std::io::Result<bool> {
        if !valid_code(code) {
            return Ok(false);
        }
        let path = self.file(code);
        if !Path::new(&path).is_file() {
            return Ok(false);
        }
        std::fs::remove_file(path)?;
        self.reload();
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(body: &str) -> Vec<String> {
        parse(body).unwrap().keys().filter(|k| *k != "_meta").cloned().collect()
    }

    /// Every built-in language has exactly the texts English has, with the same placeholders.
    #[test]
    fn builtin_languages_are_complete() {
        let en_keys = keys(BUILTIN[0].1);
        for (code, body) in BUILTIN {
            let texts = parse(body).unwrap_or_else(|e| panic!("{code}.json: {e}"));
            let mine = keys(body);
            let missing: Vec<_> = en_keys.iter().filter(|k| !mine.contains(k)).collect();
            let extra: Vec<_> = mine.iter().filter(|k| !en_keys.contains(k)).collect();
            assert!(missing.is_empty() && extra.is_empty(), "{code}.json: missing {missing:?}, unknown {extra:?}");
            assert_eq!(placeholder_problems(&texts), Vec::<String>::new(), "{code}.json: placeholders differ");
            for (k, v) in &texts {
                if k != "_meta" {
                    assert!(forms(v).unwrap().iter().all(|f| !f.trim().is_empty()), "{code}.json: {k} is empty");
                }
            }
            let name = texts["_meta"]["name"].as_str().unwrap_or("");
            assert!(!name.is_empty(), "{code}.json: _meta.name missing");
            assert!(valid_code(code));
        }
    }

    #[test]
    fn parse_refuses_bad_files() {
        assert!(parse("[]").is_err());
        assert!(parse("{\"save\": 1}").is_err());
        assert!(parse("{\"Save\": \"x\"}").is_err());
        assert!(parse("{\"_meta\": \"x\"}").is_err());
        assert!(parse("{\"save\": \"Spara\", \"_meta\": {\"name\": \"Svenska\", \"evil\": 1}}").is_ok());
    }

    /// Plural forms: `other` is required, only CLDR categories, only strings.
    #[test]
    fn plural_forms_are_read_and_checked() {
        let ok =
            parse(r#"{"rules_deleted": {"one": "1 regel raderad.", "other": "{count} regler raderade."}}"#).unwrap();
        assert_eq!(plain(&ok["rules_deleted"]), Some("{count} regler raderade."));
        assert!(parse(r#"{"rules_deleted": {"one": "x"}}"#).is_err(), "other is missing");
        assert!(parse(r#"{"rules_deleted": {"some": "x", "other": "y"}}"#).is_err(), "no CLDR category");
        assert!(parse(r#"{"rules_deleted": {"one": 1, "other": "y"}}"#).is_err());
        // One form may leave out the number, as long as the forms together use what English uses.
        assert!(placeholder_problems(&ok).is_empty());
        let lost = parse(r#"{"rules_deleted": {"one": "En regel raderad.", "other": "Regler raderade."}}"#).unwrap();
        assert_eq!(placeholder_problems(&lost), vec!["rules_deleted".to_string()]);
        // Without a number (server texts, the desktops) the other form is used.
        assert_eq!(en("rules_deleted"), "{count} rules deleted.");
    }

    #[test]
    fn folder_adds_and_overrides_with_english_fallback() {
        let dir = std::env::temp_dir().join(format!("notiflag-i18n-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let l = Locales::new(dir.to_str().unwrap());
        assert!(l.has("de") && !l.has("sv"));
        let (code, odd) =
            l.save("SV", r#"{"_meta":{"name":"Svenska"},"save":"Spara","claimed_default":"{who} fixar"}"#).unwrap();
        assert_eq!((code.as_str(), odd), ("sv", vec!["claimed_default".to_string()]));
        assert_eq!(l.text("sv", "save"), "Spara");
        assert_eq!(l.text("sv", "cancel"), en("cancel"), "falls back to English");
        assert!(l.menu().iter().any(|m| m["code"] == "sv" && m["name"] == "Svenska"));
        // Override one German text, keep the rest.
        l.save("de", r#"{"save":"Sichern"}"#).unwrap();
        assert_eq!(l.text("de", "save"), "Sichern");
        assert_eq!(l.text("de", "cancel"), "Abbrechen");
        assert!(l.remove("de").unwrap());
        assert_eq!(l.text("de", "save"), "Speichern");
        assert!(l.remove("sv").unwrap() && !l.has("sv"));
        assert!(!l.remove("../x").unwrap());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn addon_files_are_checked() {
        let good: &[(&str, &str)] = &[
            ("en", r#"{"_meta":{"name":"English"},"x_hello":"Hello {name}"}"#),
            ("de", r#"{"_meta":{"name":"Deutsch"},"x_hello":"Hallo {name}"}"#),
        ];
        assert_eq!(check_builtin(good), Vec::<String>::new());
        let bad: &[(&str, &str)] =
            &[("en", r#"{"x_hello":"Hello {name}","save":"Save"}"#), ("de", r#"{"x_hello":"Hallo","x_more":"?"}"#)];
        let problems = check_builtin(bad);
        for p in
            ["en: save is a core text", "de: x_hello placeholders differ", "de: x_more unknown", "de: save missing"]
        {
            assert!(problems.iter().any(|x| x == p), "{p} not in {problems:?}");
        }
    }

    #[test]
    fn codes() {
        assert!(valid_code("pt-br") && valid_code("zh-hans") && valid_code("en"));
        assert!(!valid_code("e") && !valid_code("../de") && !valid_code("DE") && !valid_code("-de"));
    }
}
