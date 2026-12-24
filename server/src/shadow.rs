//! Rules that never apply: an enabled rule higher up already takes everything a later rule would
//! take, because the first rule that fits wins. Only certain cases count. Where it depends on who
//! is a member of a directory group, nothing is reported.

use crate::store::{AlarmRule, Rule, Team};

/// A rule that never applies, by its place in the list, and the earlier rule that takes its place.
#[derive(Debug, PartialEq, Clone, Copy)]
pub struct Never {
    pub rule: usize,
    pub by: usize,
}

/// A wildcard pattern as tokens: `*`, `?` or a character in lower case.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Tok {
    Any,
    One,
    Char(char),
}

fn tokens(pattern: &str) -> Vec<Tok> {
    pattern
        .chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            '*' => Tok::Any,
            '?' => Tok::One,
            c => Tok::Char(c),
        })
        .collect()
}

/// Whether every text `inner` matches is matched by `outer` as well (see [`crate::glob`]).
/// `outer` is matched against `inner` itself, where a `*` of `inner` can only be taken by a `*`
/// of `outer`, and a `?` by a `?` or `*`: whatever text a wildcard of `inner` stands for, the
/// wildcard of `outer` takes it too. Never true by mistake; it may miss a rare case.
fn covers(outer: &[Tok], inner: &[Tok]) -> bool {
    let fits = |p: Tok, t: Tok| match (p, t) {
        (Tok::One, Tok::Any) => false,
        (Tok::One, _) => true,
        (Tok::Char(a), Tok::Char(b)) => a == b,
        _ => false,
    };
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star, mut mark) = (None::<usize>, 0usize);
    while ti < inner.len() {
        if pi < outer.len() && outer[pi] != Tok::Any && fits(outer[pi], inner[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < outer.len() && outer[pi] == Tok::Any {
            star = Some(pi);
            mark = ti;
            pi += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    while pi < outer.len() && outer[pi] == Tok::Any {
        pi += 1;
    }
    pi == outer.len()
}

/// A pattern with what allows quick answers before [`covers`]: with 5000 rules every pair counts.
#[derive(Debug)]
struct Pat {
    toks: Vec<Tok>,
    /// Length of the literal start, up to the first wildcard.
    head: usize,
    /// The characters it contains, and each pair of characters that stand next to each other, one
    /// bit each (folded into 64 bits). A pair of `self` must be a pair of `inner` too: neighbouring
    /// characters of `self` take neighbouring characters of `inner`.
    chars: u64,
    pairs: u64,
    /// Tokens other than `*`: each takes exactly one character.
    fixed: usize,
}

impl Pat {
    fn new(pattern: &str) -> Self {
        let toks = tokens(pattern.trim());
        let head = toks.iter().position(|t| !matches!(t, Tok::Char(_))).unwrap_or(toks.len());
        let chars = toks.iter().fold(0u64, |m, t| if let Tok::Char(c) = t { m | 1 << (*c as u32 % 64) } else { m });
        let pairs = toks.windows(2).fold(0u64, |m, w| match (w[0], w[1]) {
            (Tok::Char(a), Tok::Char(b)) => m | 1 << ((a as u32).wrapping_mul(31).wrapping_add(b as u32) % 64),
            _ => m,
        });
        let fixed = toks.iter().filter(|t| **t != Tok::Any).count();
        Pat { toks, head, chars, pairs, fixed }
    }

    /// [`covers`], after the tests that rule most pairs out at once: a character of `self` must be
    /// a character of `inner` too, `self` cannot need more characters, and a literal start must
    /// be the start of `inner`'s literal start.
    fn covers(&self, inner: &Pat) -> bool {
        self.chars & !inner.chars == 0
            && self.pairs & !inner.pairs == 0
            && self.fixed <= inner.fixed
            && self.head <= inner.head
            && self.toks[..self.head] == inner.toks[..self.head]
            && covers(&self.toks, &inner.toks)
    }
}

/// Monitoring rules: an earlier pattern that matches everything a later one matches. The three
/// texts an event is matched against are the same for both, so the earlier rule always wins, as
/// long as it is for the same integration or for all of them.
pub fn monitoring(rules: &[Rule]) -> Vec<Never> {
    let pats: Vec<Pat> = rules.iter().map(|r| Pat::new(&r.pattern)).collect();
    // The quick tests on compact lists first: most pairs end there.
    let quick: Vec<(u64, u64)> = pats.iter().map(|p| (p.chars, p.pairs)).collect();
    let mut out = Vec::new();
    for (j, inner) in pats.iter().enumerate() {
        // A rule switched off is skipped: it neither applies nor takes the place of others.
        if !rules[j].enabled {
            continue;
        }
        let (chars, pairs) = quick[j];
        let by = (0..j).find(|&i| {
            rules[i].enabled
                && (rules[i].source.is_empty() || rules[i].source == rules[j].source)
                && quick[i].0 & !chars == 0
                && quick[i].1 & !pairs == 0
                && pats[i].covers(inner)
        });
        if let Some(by) = by {
            out.push(Never { rule: j, by });
        }
    }
    out
}

/// One way a desktop raises an alarm, as far as it is known for certain.
#[derive(Debug)]
enum Who {
    Host(Pat),
    User(String),
    Group(String),
    Ou(String),
    Entra(String),
}

impl Who {
    /// Whether everyone this one stands for is also covered by `self`.
    fn covers(&self, other: &Who) -> bool {
        match (self, other) {
            (Who::Host(a), Who::Host(b)) => a.covers(b),
            (Who::User(a), Who::User(b)) | (Who::Group(a), Who::Group(b)) | (Who::Entra(a), Who::Entra(b)) => a == b,
            // A person in a sub-OU is in the OU above as well.
            (Who::Ou(a), Who::Ou(b)) => {
                a == b || (b.len() > a.len() && b.ends_with(a.as_str()) && b.as_bytes()[b.len() - a.len() - 1] == b',')
            }
            _ => false,
        }
    }
}

/// What the sources of a rule stand for, with groups of Notiflag replaced by their members.
/// `None` when a source is not understood: such a rule is neither reported nor taken as cover.
fn sources(r: &AlarmRule, teams: &[Team]) -> Option<Vec<Who>> {
    fn one(t: &str) -> Option<Who> {
        let (kind, value) = t.split_once(':')?;
        let value = value.trim();
        Some(match kind {
            "host" => Who::Host(Pat::new(value)),
            "user" => Who::User(value.to_lowercase()),
            "group" => Who::Group(value.to_lowercase()),
            "ou" => Who::Ou(value.to_lowercase()),
            "entra-group" | "entra-user" => Who::Entra(format!("{kind}:{}", value.to_lowercase())),
            _ => return None,
        })
    }
    let mut out = Vec::new();
    for s in &r.sources {
        match s.split_once(':') {
            Some(("team", name)) => {
                let team = teams.iter().find(|t| t.name.eq_ignore_ascii_case(name.trim()))?;
                for m in &team.targets {
                    out.push(one(m)?);
                }
            }
            _ => out.push(one(s)?),
        }
    }
    (!out.is_empty()).then_some(out)
}

fn bit(value: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    value.hash(&mut h);
    1 << (h.finish() % 64)
}

/// Rules of the silent alarm: an earlier enabled rule covers everyone who raises the alarm under a
/// later enabled one. Switched off rules are left out on both sides.
pub fn alarm(rules: &[AlarmRule], teams: &[Team]) -> Vec<Never> {
    let who: Vec<Option<Vec<Who>>> = rules.iter().map(|r| if r.enabled { sources(r, teams) } else { None }).collect();
    // Quick tests per rule: the kinds of sources, and one bit for each user, group or Entra ID
    // recipient (folded into 64). Every kind and every such value of a later rule must be in
    // the earlier one, since they only cover their own kind, and the same value.
    // And the characters and pairs all computer patterns of a rule share: an earlier pattern that
    // covers a later one has no character or pair the later one lacks.
    let quick: Vec<(u8, u64, u64, u64)> = who
        .iter()
        .map(|w| {
            w.iter().flatten().fold((0u8, 0u64, !0u64, !0u64), |(kinds, exact, chars, pairs), w| match w {
                Who::Host(p) => (kinds | 1, exact, chars & p.chars, pairs & p.pairs),
                Who::Ou(_) => (kinds | 2, exact, chars, pairs),
                Who::User(v) | Who::Group(v) | Who::Entra(v) => (kinds | 4, exact | bit(v), chars, pairs),
            })
        })
        .collect();
    let mut out = Vec::new();
    for (j, inner) in who.iter().enumerate() {
        let Some(inner) = inner else { continue };
        let (kinds, exact, chars, pairs) = quick[j];
        let by = (0..j).find(|&i| {
            let (k, e, c, p) = quick[i];
            k & kinds == kinds
                && e & exact == exact
                && c & !chars == 0
                && p & !pairs == 0
                && who[i].as_ref().is_some_and(|outer| inner.iter().all(|b| outer.iter().any(|a| a.covers(b))))
        });
        if let Some(by) = by {
            out.push(Never { rule: j, by });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(outer: &str, inner: &str) -> bool {
        covers(&tokens(outer), &tokens(inner))
    }

    #[test]
    fn patterns_cover_patterns() {
        assert!(c("*", "anything*") && c("*", "") && c("mail*", "MAIL01/smtp"));
        assert!(c("mail*", "mail*/smtp*") && c("*vpn*", "srv-vpn-?/x"));
        assert!(c("pc-??", "pc-0?") && c("a*c", "a?c") && c("a*", "a*b*"));
        assert!(!c("pc-??", "pc-*"), "a ? is one character, a * any number");
        assert!(!c("mail*/smtp", "mail*"), "the later rule takes more");
        assert!(!c("a?c", "a*c") && !c("abc", "a?c") && !c("pc-1", "pc-10"));
        // Every case that is reported holds for real texts.
        for (outer, inner, text) in [("*vpn*", "srv-vpn-?/x", "SRV-VPN-7/x"), ("a*", "a*b*", "aXbY")] {
            assert!(c(outer, inner) && crate::glob::matches(inner, text) && crate::glob::matches(outer, text));
        }
    }

    fn m(pattern: &str) -> Rule {
        Rule { pattern: pattern.into(), title: "t".into(), ..Default::default() }
    }

    #[test]
    fn monitoring_rules_behind_a_wider_one() {
        let rules = [m("mail*"), m("MAIL*"), m("vpn*"), m("mail01/*"), m("*"), m("db*")];
        assert_eq!(
            monitoring(&rules),
            [Never { rule: 1, by: 0 }, Never { rule: 3, by: 0 }, Never { rule: 5, by: 4 }],
            "same pattern, a narrower one, everything after *"
        );
        assert!(monitoring(&[m("mail01/*"), m("mail*")]).is_empty(), "the narrower first is fine");
        let of = |pattern: &str, source: &str| Rule { source: source.into(), ..m(pattern) };
        assert!(monitoring(&[of("*", "a"), m("mail*"), of("mail*", "b")]).len() == 1, "b is behind the one for all");
        assert!(monitoring(&[of("*", "a"), m("mail*")]).is_empty(), "alerts of other sources still reach it");
        assert_eq!(monitoring(&[of("*", "a"), of("mail*", "a")]), [Never { rule: 1, by: 0 }]);
        assert_eq!(monitoring(&[m("*"), of("mail*", "a")]), [Never { rule: 1, by: 0 }]);
    }

    fn a(name: &str, enabled: bool, sources: &[&str]) -> AlarmRule {
        AlarmRule {
            name: name.into(),
            enabled,
            sources: sources.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn alarm_rules_behind_a_wider_one() {
        let teams = [
            Team { id: "1".into(), name: "Empfang".into(), targets: vec!["host:PC-EMPFANG-*".into()], shared: false },
            Team { id: "2".into(), name: "Buchhaltung".into(), targets: vec!["group:CN=FiBu".into()], shared: false },
        ];
        let rules = [
            a("Empfang", true, &["team:Empfang"]),
            a("Empfang 1", true, &["host:pc-empfang-01"]),
            a("Aus", false, &["host:*"]),
            a("Front", true, &["host:PC-EMPFANG-*", "user:anna"]),
            a("FiBu", true, &["group:cn=fibu"]),
            a("FiBu Team", true, &["team:Buchhaltung"]),
            a("Alle", true, &["host:*"]),
            a("Anna", true, &["user:Anna"]),
            a("Rest", true, &["host:PC-*"]),
            a("Später aus", false, &["host:PC-9"]),
            a("Unbekannt", true, &["team:Nope"]),
        ];
        assert_eq!(
            alarm(&rules, &teams),
            [Never { rule: 1, by: 0 }, Never { rule: 5, by: 4 }, Never { rule: 7, by: 3 }, Never { rule: 8, by: 6 },]
        );
        // Whether anna belongs to group FiBu is not known here: no warning.
        assert!(alarm(&[a("FiBu", true, &["group:cn=fibu"]), a("Anna", true, &["user:anna"])], &teams).is_empty());
        // A rule in a sub-OU is covered by the OU above.
        let ou = [a("Haus", true, &["ou:OU=Haus,DC=x"]), a("Etage", true, &["ou:OU=1,OU=Haus,DC=x"])];
        assert_eq!(alarm(&ou, &teams), [Never { rule: 1, by: 0 }]);
    }
}
