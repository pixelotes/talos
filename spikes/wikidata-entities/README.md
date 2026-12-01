# Spike: Wikidata entities

Measures what an entities pack from Wikidata would weigh and cover. Findings
in [docs/research/wikidata-entities.md](../../docs/research/wikidata-entities.md).

Not part of the build; Python standard library only.

```bash
python3 -I extract.py OUT_DIR            # ~3.5 min, SPARQL on qlever.dev
python3 -I measure.py OUT_DIR            # builds OUT_DIR/entities.sqlite, prints the numbers
```

`extract.py` takes an optional sitelinks scale and group names
(`extract.py OUT_DIR 1 person film`). Keep `OUT_DIR` outside the repository.
