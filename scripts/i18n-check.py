#!/usr/bin/env python3
"""Checks the built-in language files against English (server/locales/*.json).

Fails on: missing or unknown keys, different placeholders, empty texts, plural forms that lack a
category the language needs. Lists, without failing: texts identical to English (some are meant
to be, like names; the list makes forgotten ones visible).

Run: python3 scripts/i18n-check.py [--identical]
"""
import json
import re
import sys
from pathlib import Path

LOCALES = Path(__file__).resolve().parent.parent / "server" / "locales"
CATEGORIES = {"zero", "one", "two", "few", "many", "other"}
# Plural categories a language needs for whole numbers (CLDR). Languages without plural nouns
# (ja, ko, zh-hans, tr) use plain strings; a plural object there only needs "other".
NEEDED = {"en": {"one"}, "de": {"one"}, "es": {"one"}, "fr": {"one"}, "it": {"one"}, "nl": {"one"},
          "pt-br": {"one"}, "pl": {"one", "few", "many"}}


def forms(value):
    return [value] if isinstance(value, str) else list(value.values())


def placeholders(value):
    return sorted({p for f in forms(value) for p in re.findall(r"\{\w+\}", f)})


def main():
    show_identical = "--identical" in sys.argv
    files = {p.stem: json.loads(p.read_text(encoding="utf-8")) for p in sorted(LOCALES.glob("*.json"))}
    en = files["en"]
    keys = [k for k in en if k != "_meta"]
    problems, identical = [], {}
    for code, texts in files.items():
        mine = {k: v for k, v in texts.items() if k != "_meta"}
        problems += [f"{code}: {k} missing" for k in keys if k not in mine]
        problems += [f"{code}: {k} unknown" for k in mine if k not in en]
        for k, v in mine.items():
            if k not in en:
                continue
            if isinstance(v, dict):
                odd = set(v) - CATEGORIES
                if odd or "other" not in v or not all(isinstance(f, str) for f in v.values()):
                    problems.append(f"{code}: {k} has invalid plural forms {sorted(v)}")
                    continue
                lacking = NEEDED.get(code, set()) - set(v)
                if lacking:
                    problems.append(f"{code}: {k} lacks the plural forms {sorted(lacking)}")
            elif not isinstance(v, str):
                problems.append(f"{code}: {k} is neither text nor plural forms")
                continue
            if any(not f.strip() for f in forms(v)):
                problems.append(f"{code}: {k} is empty")
            if placeholders(v) != placeholders(en[k]):
                problems.append(f"{code}: {k} placeholders {placeholders(v)} differ from English {placeholders(en[k])}")
            if code != "en" and forms(v) == forms(en[k]):
                identical.setdefault(code, []).append(k)
    for code, ks in identical.items():
        print(f"{code}: {len(ks)} texts identical to English" + (": " + ", ".join(ks) if show_identical else ""))
    for p in problems:
        print("::error::" + p if "GITHUB_ACTIONS" in __import__("os").environ else "PROBLEM " + p)
    print(f"{len(files)} languages, {len(keys)} texts, {len(problems)} problems")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
