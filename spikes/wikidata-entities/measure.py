#!/usr/bin/env python3
"""Spike: build a toy entities pack (SQLite) from extract.py's output and
measure what matters for the design: file size, how many claims point at
entities the pack does not name, how ambiguous names are, and how many
pages a lookup touches.

Usage: python3 -I measure.py DATA_DIR

Not the real pack format (KNOWLEDGE.md): a stand-in close enough to size it.
"""

import glob
import json
import os
import random
import sqlite3
import sys
import time
import unicodedata
from collections import Counter, defaultdict


def fold(text: str) -> str:
    text = unicodedata.normalize("NFD", text.lower())
    text = "".join(c for c in text if unicodedata.category(c) != "Mn")
    return " ".join(text.replace("ñ", "n").split())


def main() -> None:
    data = sys.argv[1]
    entities = []
    for path in sorted(glob.glob(f"{data}/*.jsonl")):
        with open(path, encoding="utf-8") as f:
            entities += [json.loads(line) for line in f]
    known = {e["id"] for e in entities}

    db_path = f"{data}/entities.sqlite"
    if os.path.exists(db_path):
        os.remove(db_path)
    db = sqlite3.connect(db_path)
    db.executescript("""
        PRAGMA page_size = 4096;
        CREATE TABLE entity (id INTEGER PRIMARY KEY, rank INTEGER,
                             label_es TEXT, label_en TEXT);
        CREATE TABLE kind (entity INTEGER, kind TEXT, PRIMARY KEY (entity, kind)) WITHOUT ROWID;
        CREATE TABLE name (form TEXT, lang TEXT, entity INTEGER, alias INTEGER);
        CREATE TABLE claim (entity INTEGER, prop INTEGER, value TEXT);
        CREATE INDEX claim_entity ON claim (entity, prop);
    """)
    names = defaultdict(set)
    by_group = Counter()
    labelled = Counter()
    props = Counter()
    outside = Counter()
    for e in entities:
        n = int(e["id"][1:])
        by_group[e["group"]] += 1
        if e["label"]["es"]:
            labelled[(e["group"], "es")] += 1
        if e["label"]["en"]:
            labelled[(e["group"], "en")] += 1
        # An entity may be in several groups (Australia: country and city;
        # Mallorca: island and city): it keeps every kind, names and claims
        # once.
        db.execute("INSERT OR IGNORE INTO kind VALUES (?,?)", (n, e["group"]))
        if db.execute("SELECT 1 FROM entity WHERE id = ?", (n,)).fetchone():
            for p, vals in e["claims"].items():
                props[(e["group"], p)] += 1
                for v in vals:
                    if not db.execute("SELECT 1 FROM claim WHERE entity=? AND prop=? AND value=?",
                                      (n, int(p[1:]), v)).fetchone():
                        db.execute("INSERT INTO claim VALUES (?,?,?)", (n, int(p[1:]), v))
            continue
        db.execute("INSERT INTO entity VALUES (?,?,?,?)",
                   (n, e["sitelinks"], e["label"]["es"], e["label"]["en"]))
        for lang in ("es", "en"):
            forms = [(e["label"][lang], 0)] + [(a, 1) for a in e["aliases"][lang]]
            for form, alias in forms:
                if not form:
                    continue
                f = fold(form)
                names[f].add(e["id"])
                db.execute("INSERT INTO name VALUES (?,?,?,?)", (f, lang, n, alias))
        for p, vals in e["claims"].items():
            props[(e["group"], p)] += 1
            for v in vals:
                if v.startswith("Q") and v[1:].isdigit() and v not in known:
                    outside[p] += 1
                db.execute("INSERT INTO claim VALUES (?,?,?)", (n, int(p[1:]), v))
    db.executescript("""
        CREATE INDEX name_form ON name (form, lang);
    """)
    db.commit()
    db.execute("VACUUM")
    db.close()
    size = os.path.getsize(db_path)

    print(f"entities: {len(entities)} " + ", ".join(f"{g} {n}" for g, n in by_group.items()))
    for g in by_group:
        print(f"  {g}: label es {labelled[(g, 'es')] / by_group[g]:.0%}, "
              f"en {labelled[(g, 'en')] / by_group[g]:.0%}; properties: "
              + ", ".join(f"{p} {props[(g, p)] / by_group[g]:.0%}"
                          for (gg, p) in sorted(props) if gg == g))
    print(f"pack: {size / 1e6:.1f} MB, {size / max(len(entities), 1):.0f} bytes per entity")
    print("claims pointing outside the pack: "
          + ", ".join(f"{p} {n}" for p, n in outside.most_common(8)))
    shared = {f: ids for f, ids in names.items() if len(ids) > 1}
    print(f"names: {len(names)} distinct forms; {len(shared)} name more than one entity "
          f"({len(shared) / max(len(names), 1):.1%})")
    for f, ids in sorted(shared.items(), key=lambda kv: -len(kv[1]))[:12]:
        print(f"  {f!r}: {len(ids)}")

    # A lookup: name -> entities (by rank) -> one property.
    db = sqlite3.connect(f"file:{db_path}?mode=ro&immutable=1", uri=True)
    db.execute("PRAGMA cache_size = -256")
    forms = random.Random(7).sample(sorted(names), min(2000, len(names)))
    t = time.perf_counter()
    for f in forms:
        rows = db.execute("SELECT e.id FROM name n JOIN entity e ON e.id = n.entity "
                          "WHERE n.form = ? ORDER BY e.rank DESC LIMIT 3", (f,)).fetchall()
        for (eid,) in rows[:1]:
            db.execute("SELECT value FROM claim WHERE entity = ? AND prop = 17", (eid,)).fetchall()
    per = (time.perf_counter() - t) / len(forms) * 1e6
    print(f"lookup name -> best entity -> one property: {per:.0f} µs each (this machine, warm)")


if __name__ == "__main__":
    main()
