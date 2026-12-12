# 0021. Currency conversion at the ECB's reference rates, kept in `user.db`

- Status: Accepted
- Date: 2026-12-12

## Context

`calc.convert` refused currencies: their value changes, and Talos held no
rates. Users ask "100 dólares en euros" often enough to want an answer, and
the honest one is approximate and dated. Talos is offline by default; the
network is given only with `--net` (ADR 0018), and a turn that changes
nothing writes nothing.

## Decision

**The European Central Bank's daily euro reference rates** are the source:
one public XML file (`eurofxref-daily.xml`), about 30 currencies, published
about 16:00 CET on TARGET working days, no key, no terms beyond attribution.
It is read without an XML library: the `Cube` elements' `time`, `currency`
and `rate` attributes, every format checked, anything else refused whole.
Cross rates go through the euro, in exact rational arithmetic.

**The rates live in the user's data** (`UserData.rates`): the day, when they
were last checked, and the rates per euro as published (text, not floats).
In `user.db` they are user schema version 3: a one-row `rates` table and a
`rate` table, rewritten with the rest of the user's data. A front end
without `user.db` keeps them in the TOML file.

**They are fetched only when a newer publication is due.** The latest
publication due is computed from the clock: 15:00 UTC (16:00 CET; an hour
late in summer, never early) on the latest TARGET working day (no weekends,
1 January, Good Friday, Easter Monday, 1 May, 25 and 26 December). Stored
rates dated on or after that day, or checked since that instant, are used
as they are: no network access and no write. Otherwise, with the network,
the file is fetched once; a good file replaces the set (`Change::Rates`)
and is written once; a failure keeps the stored set and the reply says the
rates may be out of date. With none at all, the reply says why.

**A cache refresh is not a user change.** The engine's guard that refuses a
change made on a guessed intent exempts `Change::Rates`: answering a guessed
"100 dólares en euros" does not alter anything the user owns.

**Answers say what they are.** "Aproximadamente"/"about", the ECB's day,
"reference rate", rounding to the target's minor unit. Nothing suggests the
figure is what a bank or exchange office pays.

## Consequences

- Currency answers work offline once rates were fetched; with no `--net`
  they say so. Goldens inject the rates and the network (`Given: rates`,
  `Given: network`); a test proves fresh rates neither fetch nor write.
- `user.db` moves to user schema version 3; a 0.7/0.8 file is migrated
  forward once, as ADR 0020 set out.
- The holiday rule is hard-coded. If TARGET changes its calendar, a fetch on
  a new closing day finds the previous day's file: the set is unchanged,
  `checked_at` moves, and the next due instant comes from the next day.
- `calc` declares the `network` capability.

## Alternatives considered

- **Another source** (open exchange-rate APIs): keys, terms or rate limits,
  and no clearer authority than the ECB.
- **Rates bundled at build time**: stale from the first day, with no way to
  say how stale beyond the build date.
- **A separate cache file**: one more file to locate, lock and migrate; the
  user's data already has an atomic writer and a migration path.
- **Refusing currencies**: honest, but less useful than a dated, approximate
  answer that says where it comes from.
