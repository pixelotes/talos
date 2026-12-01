#!/usr/bin/env python3
"""Exports the Wikidata snapshot of the works entities pack (ADR 0019,
first cut): films with their directors and literary works with their
authors, names in Spanish and English.

Usage: python3 -I export-works.py OUT_DIR

Writes three tab-separated files into OUT_DIR, each starting with comment
lines (`# `) that give the date, the endpoint and the queries:

- works.tsv:  item, kind (film|book), sitelinks, year (earliest date, may be empty)
- names.tsv:  item, lang (es|en), role (label|alias), text
- claims.tsv: item, predicate (directed_by|written_by), value item

Names cover the works and the people they point at. A `mul` (multilingual)
name stands for both languages where a language has none of its own. Plain queries, no
aggregation (the spike lost labels to GROUP_CONCAT/SAMPLE on QLever).
Stdlib only; run on a developer's machine, never at build or run time.
"""

import datetime
import json
import sys
import urllib.parse
import urllib.request

ENDPOINT = "https://qlever.dev/api/wikidata"
UA = "TalosPackBuilder/0.1 (offline assistant knowledge pack export)"
PREFIXES = """PREFIX wd: <http://www.wikidata.org/entity/>
PREFIX wdt: <http://www.wikidata.org/prop/direct/>
PREFIX wikibase: <http://wikiba.se/ontology#>
PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>
PREFIX skos: <http://www.w3.org/2004/02/skos/core#>
"""

# kind: (class, property, predicate, least sitelinks)
KINDS = {
    "film": ("Q11424", "P57", "directed_by", 15),
    "book": ("Q7725634", "P50", "written_by", 10),
}


def run(query: str) -> list:
    data = urllib.parse.urlencode({"query": PREFIXES + query}).encode()
    request = urllib.request.Request(
        ENDPOINT,
        data=data,
        headers={"Accept": "application/sparql-results+json", "User-Agent": UA,
                 "Content-Type": "application/x-www-form-urlencoded"},
    )
    with urllib.request.urlopen(request, timeout=300) as response:
        return json.load(response)["results"]["bindings"]


def qid(binding: dict) -> str:
    value = binding["value"]
    if not value.startswith("http://www.wikidata.org/entity/Q"):
        raise ValueError(f"not an item: {value}")
    return value.rsplit("/", 1)[1]


def clean(text: str) -> str:
    return " ".join(text.replace("\t", " ").split())


def main() -> None:
    out = sys.argv[1]
    queries = []
    works, names, claims = {}, set(), set()
    for kind, (cls, prop, predicate, least) in KINDS.items():
        # "Unknown value" is a blank node, not an item: such a value is left out.
        selection = (f"?x wdt:P31/wdt:P279* wd:{cls} . ?x wdt:{prop} ?v . "
                     f"FILTER(STRSTARTS(STR(?v), \"http://www.wikidata.org/entity/Q\")) "
                     f"?x wikibase:sitelinks ?n . FILTER(?n >= {least})")
        q_items = f"SELECT DISTINCT ?x ?n WHERE {{ {selection} }}"
        q_claims = f"SELECT DISTINCT ?x ?v WHERE {{ {selection} }}"
        q_dates = (f"SELECT DISTINCT ?x ?d WHERE {{ {selection} . ?x wdt:P577 ?d }}")
        q_names = (f"SELECT DISTINCT ?x ?l WHERE {{ {selection} . ?x rdfs:label ?l . "
                   f"FILTER(LANG(?l) = \"es\" || LANG(?l) = \"en\" || LANG(?l) = \"mul\") }}")
        q_aliases = (f"SELECT DISTINCT ?x ?l WHERE {{ {selection} . ?x skos:altLabel ?l . "
                     f"FILTER(LANG(?l) = \"es\" || LANG(?l) = \"en\" || LANG(?l) = \"mul\") }}")
        q_people = (f"SELECT DISTINCT ?v ?l WHERE {{ {selection} . ?v rdfs:label ?l . "
                    f"FILTER(LANG(?l) = \"es\" || LANG(?l) = \"en\" || LANG(?l) = \"mul\") }}")
        queries += [q_items, q_claims, q_dates, q_names, q_aliases, q_people]
        for b in run(q_items):
            works[qid(b["x"])] = [kind, int(b["n"]["value"]), ""]
        for b in run(q_claims):
            claims.add((qid(b["x"]), predicate, qid(b["v"])))
        for b in run(q_dates):
            item, year = qid(b["x"]), b["d"]["value"][:5].lstrip("+")
            if year.lstrip("-")[:4].isdigit():
                y = year[:4] if not year.startswith("-") else year[:5]
                if not works[item][2] or int(y) < int(works[item][2]):
                    works[item][2] = y
        for query, var, role in [(q_names, "x", "label"), (q_aliases, "x", "alias"),
                                 (q_people, "v", "label")]:
            for b in run(query):
                text = clean(b["l"]["value"])
                if text:
                    names.add((qid(b[var]), b["l"]["xml:lang"], role, text))
        print(f"{kind}: {sum(1 for w in works.values() if w[0] == kind)} works", file=sys.stderr)

    # Wikidata keeps a name that is the same in every language once, as
    # `mul`, and drops the per-language copies: a `mul` name stands for
    # Spanish and English wherever that language has none of that role.
    have = {(item, lang, role) for item, lang, role, _ in names if lang != "mul"}
    for item, lang, role, text in sorted(n for n in names if n[1] == "mul"):
        for code in ("es", "en"):
            if (item, code, role) not in have:
                names.add((item, code, role, text))
    names = {n for n in names if n[1] != "mul"}

    today = datetime.date.today().isoformat()
    header = [f"# Wikidata snapshot for the works entities pack, taken {today}",
              f"# endpoint: {ENDPOINT}"] + [f"# query: {' '.join(q.split())}" for q in queries]
    rows = {
        "works.tsv": sorted((item, k, str(n), y) for item, (k, n, y) in works.items()),
        "names.tsv": sorted(names),
        "claims.tsv": sorted(claims),
    }
    for name, lines in rows.items():
        with open(f"{out}/{name}", "w", encoding="utf-8") as f:
            f.write("\n".join(header) + "\n")
            for line in lines:
                f.write("\t".join(line) + "\n")
        print(f"{name}: {len(lines)} rows", file=sys.stderr)


if __name__ == "__main__":
    main()
