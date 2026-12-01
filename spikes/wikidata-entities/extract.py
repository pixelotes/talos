#!/usr/bin/env python3
"""Spike: pull a popular subset of Wikidata by SPARQL for a few kinds of
entity and a few properties each, to measure size, coverage and name
ambiguity before designing an entities pack (ROADMAP "After 1.0").

Usage: python3 -I extract.py OUT_DIR [MIN_SITELINKS_SCALE] [GROUP ...]

Writes one JSON-lines file per group into OUT_DIR. Each line is an entity:
{"id": "Q90", "group": "city", "sitelinks": 250, "label": {"es":…,"en":…},
 "aliases": {"es": […], "en": […]}, "claims": {"P17": ["Q142"], …}}

Not part of the build. Stdlib only. Uses the public Wikidata Query Service
with a generic User-Agent; queries are paged to stay under its timeout.
"""

import json
import sys
import time
import urllib.parse
import urllib.request

# QLever (University of Freiburg) answers bulk queries the Wikidata Query
# Service times out on; same data, needs explicit prefixes.
ENDPOINT = "https://qlever.dev/api/wikidata"
PREFIXES = """PREFIX wd: <http://www.wikidata.org/entity/>
PREFIX wdt: <http://www.wikidata.org/prop/direct/>
PREFIX wikibase: <http://wikiba.se/ontology#>
PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>
PREFIX skos: <http://www.w3.org/2004/02/skos/core#>
PREFIX schema: <http://schema.org/>
"""
UA = "TalosSpike/0.1 (offline assistant research prototype)"

ESWIKI = "?article schema:about ?x ; schema:isPartOf <https://es.wikipedia.org/> ."

# group: (selection triple patterns, min sitelinks, properties, page key)
GROUPS = {
    "country": ("?x wdt:P31 wd:Q3624078 .", 0, ["P36", "P38", "P37", "P1082", "P30"]),
    "city": ("?x wdt:P1082 ?pop . FILTER(?pop >= 100000) ?x wdt:P17 ?cc ; wdt:P625 ?coord .", 15,
             ["P17", "P1082", "P131"]),
    "person": ("?x wdt:P31 wd:Q5 .", 40, ["P569", "P570", "P19", "P27", "P106"]),
    "book": ("?x wdt:P31 wd:Q7725634 .", 10, ["P50", "P577"]),
    "film": ("?x wdt:P31 wd:Q11424 .", 20, ["P57", "P577"]),
    # Added at the owner's request (2026-12-01).
    "element": ("?x wdt:P31 wd:Q11344 ; wdt:P1086 ?z .", 0,
                ["P246", "P1086", "P2067", "P61", "P575"]),
    "language": ("VALUES ?cls { wd:Q1288568 wd:Q33742 wd:Q34770 } ?x wdt:P31 ?cls .", 30,
                 ["P17", "P1098", "P218", "P279", "P282"]),
    "river": ("?x wdt:P31 wd:Q4022 .", 20, ["P403", "P2043", "P17", "P885"]),
    "island": ("?x wdt:P31 wd:Q23442 .", 20, ["P17", "P2046", "P206", "P1082"]),
    # Administrative divisions and municipalities, with an article in the
    # Spanish Wikipedia (sitelinks alone favour bot-made wikis).
    "admin1": ("?x wdt:P31/wdt:P279* wd:Q10864048 . " + ESWIKI, 0,
               ["P17", "P36", "P1082", "P2046"]),
    "admin2": ("?x wdt:P31/wdt:P279* wd:Q12357832 . " + ESWIKI, 20,
               ["P17", "P36", "P131", "P1082", "P2046"]),
    "municipality": ("?x wdt:P31/wdt:P279* wd:Q15284 . " + ESWIKI, 40,
                     ["P17", "P131", "P1082", "P2046", "P2044"]),
    "municipality_es": ("?x wdt:P31/wdt:P279* wd:Q15284 ; wdt:P17 wd:Q29 . " + ESWIKI, 0,
                        ["P17", "P131", "P1082", "P2046", "P2044"]),
}


def sparql(query: str, tries: int = 4) -> list:
    data = urllib.parse.urlencode({"query": PREFIXES + query}).encode()
    req = urllib.request.Request(
        ENDPOINT,
        data=data,
        headers={"Accept": "application/sparql-results+json", "User-Agent": UA,
                 "Content-Type": "application/x-www-form-urlencoded"},
    )
    for attempt in range(tries):
        try:
            with urllib.request.urlopen(req, timeout=90) as r:
                return json.load(r)["results"]["bindings"]
        except Exception as e:  # noqa: BLE001 — a spike: retry, then give up
            wait = 10 * (attempt + 1)
            print(f"  retry in {wait}s: {e}", file=sys.stderr)
            time.sleep(wait)
    raise RuntimeError("query failed")


def qid(uri: str) -> str:
    return uri.rsplit("/", 1)[-1]


def ids(group: str, min_links: int) -> list:
    """The entity ids of a group, most linked first."""
    select, base, _ = GROUPS[group]
    q = f"""SELECT DISTINCT ?x ?n WHERE {{ {select} ?x wikibase:sitelinks ?n .
             FILTER(?n >= {max(min_links, 1)}) }}"""
    rows = sparql(q)
    seen = {}
    for b in rows:
        seen[qid(b["x"]["value"])] = int(b["n"]["value"])
    return sorted(seen.items(), key=lambda kv: -kv[1])


def details(group: str, batch: list) -> list:
    _, _, props = GROUPS[group]
    values = " ".join(f"wd:{q}" for q, _ in batch)
    # QLever wants strings in GROUP_CONCAT and labels out of the GROUP BY.
    prop_vars = " ".join(f"(GROUP_CONCAT(DISTINCT STR(?v{p}); separator='|') AS ?{p})" for p in props)
    optionals = "\n".join(f"OPTIONAL {{ ?x wdt:{p} ?v{p} . }}" for p in props)
    q = f"""SELECT ?x (SAMPLE(?les0) AS ?les) (SAMPLE(?len0) AS ?len)
        (GROUP_CONCAT(DISTINCT STR(?aes); separator='|') AS ?aliases_es)
        (GROUP_CONCAT(DISTINCT STR(?aen); separator='|') AS ?aliases_en)
        {prop_vars}
      WHERE {{
        VALUES ?x {{ {values} }}
        OPTIONAL {{ ?x rdfs:label ?les0 FILTER(lang(?les0) = "es") }}
        OPTIONAL {{ ?x rdfs:label ?len0 FILTER(lang(?len0) = "en") }}
        OPTIONAL {{ ?x skos:altLabel ?aes FILTER(lang(?aes) = "es") }}
        OPTIONAL {{ ?x skos:altLabel ?aen FILTER(lang(?aen) = "en") }}
        {optionals}
      }} GROUP BY ?x"""
    out = []
    links = dict(batch)
    for b in sparql(q):
        x = qid(b["x"]["value"])
        get = lambda k: b.get(k, {}).get("value", "")  # noqa: E731
        claims = {}
        for p in props:
            vals = [v for v in get(p).split("|") if v]
            vals = [qid(v) if v.startswith("http://www.wikidata.org/entity/") else v for v in vals]
            if vals:
                claims[p] = vals
        out.append({
            "id": x, "group": group, "sitelinks": links.get(x, 0),
            "label": {"es": get("les"), "en": get("len")},
            "aliases": {"es": [a for a in get("aliases_es").split("|") if a],
                        "en": [a for a in get("aliases_en").split("|") if a]},
            "claims": claims,
        })
    return out


def main() -> None:
    out_dir = sys.argv[1]
    scale = float(sys.argv[2]) if len(sys.argv) > 2 else 1.0
    only = set(sys.argv[3:])
    for group, (_, base, _) in GROUPS.items():
        if only and group not in only:
            continue
        min_links = int(base * scale)
        t = time.time()
        found = ids(group, min_links)
        print(f"{group}: {len(found)} ids (sitelinks >= {min_links}) in {time.time() - t:.0f}s",
              file=sys.stderr)
        with open(f"{out_dir}/{group}.jsonl", "w", encoding="utf-8") as f:
            for i in range(0, len(found), 400):
                for e in details(group, found[i:i + 400]):
                    f.write(json.dumps(e, ensure_ascii=False) + "\n")
                time.sleep(1)
        print(f"  details in {time.time() - t:.0f}s", file=sys.stderr)


if __name__ == "__main__":
    main()
