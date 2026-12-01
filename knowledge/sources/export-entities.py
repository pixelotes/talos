#!/usr/bin/env python3
"""Exports the Wikidata snapshot of the entities pack (ADR 0019): works,
places, people, chemical elements, languages, rivers and islands, with the
properties the `entities` skill answers, names in Spanish and English.

Usage: python3 -I export-entities.py OUT_DIR

Writes four tab-separated files into OUT_DIR, each starting with comment
lines (`# `) that give the date, the endpoint and the selections:

- entities.tsv: item, kind, sitelinks      (one row per kind an item has)
- names.tsv:    item, lang (es|en), role (label|alias), text
- claims.tsv:   item, predicate, value item
- literals.tsv: item, predicate, value     (dates, numbers in SI units, symbols)

Names cover the selected items and every item a claim points at (a
country, a sea, an occupation). A `mul` (multilingual) name stands for a
language that has none of its own. Quantities are the best-ranked
statement's value normalised to SI (area in m², length and elevation in m).
Plain queries, no aggregation (the spike lost labels to it on QLever).
Stdlib only; run on a developer's machine, never at build or run time.
"""

import datetime
import json
import sys
import time
import urllib.parse
import urllib.request

ENDPOINT = "https://qlever.dev/api/wikidata"
UA = "TalosPackBuilder/0.1 (offline assistant knowledge pack export)"
PREFIXES = """PREFIX wd: <http://www.wikidata.org/entity/>
PREFIX wdt: <http://www.wikidata.org/prop/direct/>
PREFIX p: <http://www.wikidata.org/prop/>
PREFIX ps: <http://www.wikidata.org/prop/statement/>
PREFIX psn: <http://www.wikidata.org/prop/statement/value-normalized/>
PREFIX wikibase: <http://wikiba.se/ontology#>
PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>
PREFIX skos: <http://www.w3.org/2004/02/skos/core#>
PREFIX schema: <http://schema.org/>
"""
ESWIKI = "?article schema:about ?x ; schema:isPartOf <https://es.wikipedia.org/> ."
ITEM = 'FILTER(STRSTARTS(STR(?v), "http://www.wikidata.org/entity/Q"))'

# Properties: Wikidata id -> (predicate, how it is read).
#   item: the value is an item (named in the pack)
#   text: the value as written (a date, a symbol, a number)
#   best: the best-ranked statement's plain value (a count)
#   si:   the best-ranked statement's value normalised to SI units
PROPERTIES = {
    "P57": ("directed_by", "item"), "P50": ("written_by", "item"),
    "P36": ("capital", "item"), "P17": ("country", "item"),
    "P131": ("located_in", "item"), "P30": ("continent", "item"),
    "P38": ("currency", "item"), "P37": ("official_language", "item"),
    "P19": ("born_in", "item"), "P20": ("died_in", "item"),
    "P27": ("nationality", "item"), "P106": ("occupation", "item"),
    "P403": ("mouth", "item"), "P206": ("body_of_water", "item"),
    "P577": ("published", "text"), "P569": ("born_on", "text"),
    "P570": ("died_on", "text"), "P246": ("symbol", "text"),
    "P1086": ("atomic_number", "text"),
    "P1082": ("population", "best"), "P1098": ("speakers", "best"),
    "P2046": ("area", "si"), "P2043": ("length", "si"), "P2044": ("elevation", "si"),
}

# kind: (selection of ?x, least sitelinks, properties)
GROUPS = {
    "film": (f"?x wdt:P31/wdt:P279* wd:Q11424 ; wdt:P57 ?d . FILTER(STRSTARTS(STR(?d), \"http://www.wikidata.org/entity/Q\"))",
             15, ["P57", "P577"]),
    "book": (f"?x wdt:P31/wdt:P279* wd:Q7725634 ; wdt:P50 ?a . FILTER(STRSTARTS(STR(?a), \"http://www.wikidata.org/entity/Q\"))",
             10, ["P50", "P577"]),
    "country": ("?x wdt:P31 wd:Q3624078 .", 0, ["P36", "P30", "P38", "P37", "P1082", "P2046"]),
    "city": ("?x wdt:P1082 ?pop . FILTER(?pop >= 100000) ?x wdt:P17 ?cc ; wdt:P625 ?coord .", 15,
             ["P17", "P131", "P1082", "P2046", "P2044"]),
    "person": ("?x wdt:P31 wd:Q5 .", 40, ["P569", "P570", "P19", "P20", "P27", "P106"]),
    "element": ("?x wdt:P31 wd:Q11344 ; wdt:P1086 ?z .", 0, ["P246", "P1086"]),
    "language": ("VALUES ?cls { wd:Q1288568 wd:Q33742 wd:Q34770 } ?x wdt:P31 ?cls .", 30,
                 ["P17", "P1098"]),
    "river": ("?x wdt:P31 wd:Q4022 .", 20, ["P403", "P2043", "P17"]),
    "island": ("?x wdt:P31 wd:Q23442 .", 20, ["P17", "P206", "P1082", "P2046"]),
    "admin1": ("?x wdt:P31/wdt:P279* wd:Q10864048 . " + ESWIKI, 0,
               ["P17", "P36", "P1082", "P2046"]),
    "admin2": ("?x wdt:P31/wdt:P279* wd:Q12357832 . " + ESWIKI, 20,
               ["P17", "P36", "P131", "P1082", "P2046"]),
    "municipality": ("?x wdt:P31/wdt:P279* wd:Q15284 . " + ESWIKI, 40,
                     ["P17", "P131", "P1082", "P2046", "P2044"]),
    "municipality_es": ("?x wdt:P31/wdt:P279* wd:Q15284 ; wdt:P17 wd:Q29 . " + ESWIKI, 0,
                        ["P17", "P131", "P1082", "P2046", "P2044"]),
}


def run(query: str) -> list:
    data = urllib.parse.urlencode({"query": PREFIXES + query}).encode()
    request = urllib.request.Request(
        ENDPOINT, data=data,
        headers={"Accept": "application/sparql-results+json", "User-Agent": UA,
                 "Content-Type": "application/x-www-form-urlencoded"})
    for attempt in range(4):
        try:
            with urllib.request.urlopen(request, timeout=600) as response:
                return json.load(response)["results"]["bindings"]
        except Exception as e:  # noqa: BLE001 — retry, then give up
            print(f"  retry ({e})", file=sys.stderr)
            time.sleep(10 * (attempt + 1))
    raise RuntimeError("query failed")


def qid(binding: dict) -> str:
    value = binding["value"]
    if not value.startswith("http://www.wikidata.org/entity/Q"):
        raise ValueError(f"not an item: {value}")
    return value.rsplit("/", 1)[1]


def clean(text: str) -> str:
    return " ".join(text.replace("\t", " ").split())


def number(text: str) -> str:
    """A number as the pack keeps it: no exponent, no trailing zeros."""
    value = float(text)
    if value == int(value) and abs(value) < 1e18:
        return str(int(value))
    return f"{value:.6f}".rstrip("0").rstrip(".")


def main() -> None:
    out = sys.argv[1]
    kinds, names, claims, literals, queries = set(), set(), set(), set(), []
    for kind, (select, least, props) in GROUPS.items():
        selection = f"{select} ?x wikibase:sitelinks ?n . FILTER(?n >= {least})"
        found = run(f"SELECT DISTINCT ?x ?n WHERE {{ {selection} }}")
        for b in found:
            kinds.add((qid(b["x"]), kind, b["n"]["value"]))
        queries.append(selection)
        for var, pred, role in [("x", "rdfs:label", "label"), ("x", "skos:altLabel", "alias")]:
            q = (f"SELECT DISTINCT ?x ?l WHERE {{ {selection} . ?x {pred} ?l . "
                 f"FILTER(LANG(?l) = \"es\" || LANG(?l) = \"en\" || LANG(?l) = \"mul\") }}")
            for b in run(q):
                text = clean(b["l"]["value"])
                if text:
                    names.add((qid(b[var]), b["l"]["xml:lang"], role, text))
        for prop in props:
            predicate, how = PROPERTIES[prop]
            if how == "item":
                q = f"SELECT DISTINCT ?x ?v WHERE {{ {selection} . ?x wdt:{prop} ?v . {ITEM} }}"
                for b in run(q):
                    claims.add((qid(b["x"]), predicate, qid(b["v"])))
                q = (f"SELECT DISTINCT ?v ?l WHERE {{ {selection} . ?x wdt:{prop} ?v . {ITEM} "
                     f"?v rdfs:label ?l . FILTER(LANG(?l) = \"es\" || LANG(?l) = \"en\" || LANG(?l) = \"mul\") }}")
                for b in run(q):
                    text = clean(b["l"]["value"])
                    if text:
                        names.add((qid(b["v"]), b["l"]["xml:lang"], "label", text))
            elif how == "text":
                q = f"SELECT DISTINCT ?x ?v WHERE {{ {selection} . ?x wdt:{prop} ?v }}"
                for b in run(q):
                    value = clean(b["v"]["value"])
                    if value and not value.startswith("http"):
                        literals.add((qid(b["x"]), predicate, value))
            else:
                path = f"ps:{prop}" if how == "best" else f"psn:{prop}/wikibase:quantityAmount"
                q = (f"SELECT DISTINCT ?x ?v WHERE {{ {selection} . ?x p:{prop} ?st . "
                     f"?st a wikibase:BestRank . ?st {path} ?v }}")
                for b in run(q):
                    try:
                        literals.add((qid(b["x"]), predicate, number(b["v"]["value"])))
                    except ValueError:
                        pass
        print(f"{kind}: {len(found)} items", file=sys.stderr)

    # A `mul` name stands for es and en wherever that language has none.
    have = {(i, lang, role) for i, lang, role, _ in names if lang != "mul"}
    for item, lang, role, text in sorted(n for n in names if n[1] == "mul"):
        for code in ("es", "en"):
            if (item, code, role) not in have:
                names.add((item, code, role, text))
    names = {n for n in names if n[1] != "mul"}

    today = datetime.date.today().isoformat()
    header = [f"# Wikidata snapshot for the entities pack, taken {today}",
              f"# endpoint: {ENDPOINT}"] + [f"# selection: {' '.join(q.split())}" for q in queries]
    files = {"entities.tsv": kinds, "names.tsv": names, "claims.tsv": claims,
             "literals.tsv": literals}
    for name, rows in files.items():
        with open(f"{out}/{name}", "w", encoding="utf-8") as f:
            f.write("\n".join(header) + "\n")
            for row in sorted(rows):
                f.write("\t".join(row) + "\n")
        print(f"{name}: {len(rows)} rows", file=sys.stderr)


if __name__ == "__main__":
    main()
