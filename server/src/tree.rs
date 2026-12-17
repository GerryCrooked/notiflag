//! Folders for rules (0.12): each rule is in one folder (`Site North/IT`) or in none, folders may
//! have sub-folders, three levels at most.
//!
//! The list of rules stays the one thing that counts: rules are tried from top to bottom. Before
//! a list is stored, [`arrange`] puts the rules of each folder next to each other, folders where
//! their first rule was. So the list is always the tree as it reads fully opened, from top to
//! bottom, and the running number of a rule is its place in both. A folder has no state of its
//! own: it exists as long as a rule is in it.

use std::collections::HashMap;

/// Levels of folders at most, and the length of one folder's name.
pub const MAX_DEPTH: usize = 3;
pub const MAX_FOLDER_NAME: usize = 60;
/// Separates the levels of a folder.
pub const SEP: char = '/';

/// Why a folder cannot be used: an error key of the language files.
pub type FolderError = &'static str;

/// A folder as stored: levels trimmed, empty levels dropped. Empty means no folder.
pub fn clean(raw: &str) -> Result<String, FolderError> {
    let mut levels = Vec::new();
    for level in raw.split(SEP) {
        let level: String = level.trim().chars().filter(|c| !c.is_control()).collect();
        let level = level.trim();
        if level.is_empty() {
            continue;
        }
        if level.chars().count() > MAX_FOLDER_NAME {
            return Err("err_folder_name");
        }
        levels.push(level.to_string());
    }
    if levels.len() > MAX_DEPTH {
        return Err("err_folder_depth");
    }
    Ok(levels.join(&SEP.to_string()))
}

/// `folder` itself or one of its sub-folders, without regard to case.
pub fn within(folder: &str, of: &str) -> bool {
    let (f, o) = (folder.to_lowercase(), of.to_lowercase());
    o.is_empty() || f == o || f.starts_with(&format!("{o}{SEP}"))
}

/// The folder a folder is in ("" at the top), and its own name.
pub fn split(folder: &str) -> (&str, &str) {
    match folder.rfind(SEP) {
        Some(at) => (&folder[..at], &folder[at + 1..]),
        None => ("", folder),
    }
}

pub fn join(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        name.to_string()
    } else {
        format!("{parent}{SEP}{name}")
    }
}

pub fn depth(folder: &str) -> usize {
    if folder.is_empty() {
        0
    } else {
        folder.split(SEP).count()
    }
}

#[derive(Default)]
struct Node {
    /// Rules (by their place in the list) and sub-folders, in the order they first came up.
    items: Vec<Item>,
    folders: HashMap<String, usize>,
}

enum Item {
    Rule(usize),
    Folder(Node),
}

impl Node {
    fn flatten(self, out: &mut Vec<usize>) {
        for item in self.items {
            match item {
                Item::Rule(at) => out.push(at),
                Item::Folder(node) => node.flatten(out),
            }
        }
    }
}

/// Puts the rules of each folder next to each other, where the folder's first rule was, and
/// spells every folder the way it first came up (folders are told apart without regard to case).
/// Rules keep their order otherwise. Folders must be [`clean`].
pub fn arrange<R>(rules: &mut Vec<R>, folder: impl Fn(&R) -> &str, set_folder: impl Fn(&mut R, String)) {
    // One spelling per folder: the first.
    let mut spelling: HashMap<String, String> = HashMap::new();
    let mut root = Node::default();
    for (at, r) in rules.iter().enumerate() {
        let mut node = &mut root;
        let mut path = String::new();
        let mut spelled = String::new();
        for level in folder(r).split(SEP).filter(|l| !l.is_empty()) {
            path = join(&path, &level.to_lowercase());
            spelled = spelling.entry(path.clone()).or_insert_with(|| join(&spelled, level)).clone();
            let key = level.to_lowercase();
            let index = match node.folders.get(&key) {
                Some(&i) => i,
                None => {
                    node.items.push(Item::Folder(Node::default()));
                    node.folders.insert(key, node.items.len() - 1);
                    node.items.len() - 1
                }
            };
            node = match &mut node.items[index] {
                Item::Folder(n) => n,
                Item::Rule(_) => unreachable!("folders only"),
            };
        }
        node.items.push(Item::Rule(at));
    }
    let mut order = Vec::with_capacity(rules.len());
    root.flatten(&mut order);
    // The spelling of each rule's folder, then the new order.
    let spelled: Vec<String> = rules
        .iter()
        .map(|r| {
            let mut path = String::new();
            for level in folder(r).split(SEP).filter(|l| !l.is_empty()) {
                path = join(&path, &level.to_lowercase());
            }
            spelling.get(&path).cloned().unwrap_or_default()
        })
        .collect();
    let mut slots: Vec<Option<R>> = rules.drain(..).map(Some).collect();
    for at in order {
        let mut r = slots[at].take().expect("each rule once");
        if folder(&r) != spelled[at] {
            set_folder(&mut r, spelled[at].clone());
        }
        rules.push(r);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Debug, PartialEq)]
    struct R(&'static str, String);

    fn list(items: &[(&'static str, &str)]) -> Vec<R> {
        items.iter().map(|(n, f)| R(n, f.to_string())).collect()
    }
    fn names(rules: &[R]) -> Vec<&str> {
        rules.iter().map(|r| r.0).collect()
    }
    fn arranged(mut rules: Vec<R>) -> Vec<R> {
        arrange(&mut rules, |r| &r.1, |r, f| r.1 = f);
        rules
    }

    #[test]
    fn folders_are_cleaned() {
        assert_eq!(clean(" Nord / EDV /").unwrap(), "Nord/EDV");
        assert_eq!(clean("").unwrap(), "");
        assert_eq!(clean(" / ").unwrap(), "");
        assert_eq!(clean("a/b/c").unwrap(), "a/b/c");
        assert_eq!(clean("a/b/c/d").unwrap_err(), "err_folder_depth");
        assert_eq!(clean(&"x".repeat(MAX_FOLDER_NAME + 1)).unwrap_err(), "err_folder_name");
        assert!(within("Nord/EDV", "nord") && within("Nord", "Nord") && within("x", ""));
        assert!(!within("Nordost", "Nord") && !within("Nord", "Nord/EDV"));
        assert_eq!(split("a/b/c"), ("a/b", "c"));
        assert_eq!(split("a"), ("", "a"));
        assert_eq!(depth(""), 0);
        assert_eq!(depth("a/b"), 2);
    }

    #[test]
    fn the_rules_of_a_folder_stand_together_where_it_first_came_up() {
        let rules =
            list(&[("1", ""), ("2", "Nord"), ("3", ""), ("4", "Süd"), ("5", "Nord/EDV"), ("6", "Nord"), ("7", "")]);
        assert_eq!(names(&arranged(rules)), ["1", "2", "5", "6", "3", "4", "7"]);
    }

    #[test]
    fn without_folders_nothing_moves() {
        let rules = list(&[("a", ""), ("b", ""), ("c", "")]);
        assert_eq!(arranged(rules.clone()), rules);
    }

    #[test]
    fn folders_are_told_apart_without_case_and_keep_their_first_spelling() {
        let rules = arranged(list(&[("1", "Nord/EDV"), ("2", "nord/edv"), ("3", "NORD/Kasse")]));
        assert_eq!(rules.iter().map(|r| r.1.as_str()).collect::<Vec<_>>(), ["Nord/EDV", "Nord/EDV", "Nord/Kasse"]);
    }

    /// The tree as the web UI draws it, fully opened, read from top to bottom: rules of a folder,
    /// with its sub-folders where they first came up. It must be the order the rules are tried in.
    fn tree_order(rules: &[R]) -> Vec<&str> {
        fn walk<'a>(rules: &'a [R], at: &str, out: &mut Vec<&'a str>, seen: &mut Vec<String>) {
            for r in rules {
                let f = r.1.to_lowercase();
                if f == at {
                    out.push(r.0);
                } else if within(&f, at) {
                    let rest = if at.is_empty() { f.as_str() } else { &f[at.len() + 1..] };
                    let child = join(at, rest.split(SEP).next().unwrap());
                    if !seen.contains(&child) {
                        seen.push(child.clone());
                        walk(rules, &child, out, seen);
                    }
                }
            }
        }
        let mut out = Vec::new();
        walk(rules, "", &mut out, &mut Vec::new());
        out
    }

    #[test]
    fn tree_and_evaluation_have_the_same_order() {
        // Many lists, built from a fixed seed: folders, sub-folders and rules mixed at random.
        let folders = ["", "", "A", "a/x", "A/X/1", "B", "B/y", "c", "C/z/9"];
        let mut seed: u64 = 0x5eed;
        let mut next = |n: u64| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) % n
        };
        let labels: Vec<&'static str> = (0..60).map(|n| &*Box::leak(n.to_string().into_boxed_str())).collect();
        for _ in 0..500 {
            let len = next(60) as usize;
            let rules: Vec<R> =
                (0..len).map(|n| R(labels[n], folders[next(folders.len() as u64) as usize].to_string())).collect();
            let once = arranged(rules.clone());
            assert_eq!(names(&once), tree_order(&once), "the tree reads like the list is tried");
            assert_eq!(arranged(once.clone()), once, "arranging twice changes nothing");
            let mut sorted = names(&once);
            sorted.sort();
            let mut all = names(&rules);
            all.sort();
            assert_eq!(sorted, all, "no rule is lost or doubled");
        }
    }
}
