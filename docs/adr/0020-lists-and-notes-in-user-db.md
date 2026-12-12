# 0020. Lists and notes in `user.db`, with the user tables versioned apart

- Status: Accepted
- Date: 2026-12-12

## Context

The user wants Talos to keep lists («la lista de la compra») and short
notes, across restarts and across conversations, as it keeps their name,
place and units. `user.db` (DESIGN.md section 7) already holds those and the
correction table, read whole at start and rewritten in one transaction when
a turn changes them; a turn that changes nothing writes nothing.

`user.db` and every pack share the knowledge schema and its version
(`meta.schema_version`). A pack is built for exactly one schema version and
refused otherwise. Adding the user's tables in a new schema version would
make every installed pack stale for a change that is not theirs.

## Decision

**Three tables in `user.db`**, created by migration at start:

```sql
list      (id INTEGER PRIMARY KEY, name TEXT, name_key TEXT UNIQUE, created_at INTEGER)
list_item (list_id INTEGER, text TEXT, text_key TEXT, added_at INTEGER, UNIQUE (list_id, text_key))
note      (id INTEGER PRIMARY KEY, text TEXT, added_at INTEGER)
```

Names and items keep the text as written and a key (the match form without
edge punctuation) duplicates are found by. Order is row order: oldest first.

**The user tables get their own version**, `meta.user_schema_version`, now 2.
A `user.db` without the key is version 1 (what the knowledge schema's
version 1 created: preferences and corrections). Packs keep
`schema_version` 1 and are untouched. A `user.db` whose user version is
newer than this Talos knows is refused and left as it is, like a newer
knowledge schema. Reading an older one migrates it once, at start.

**The same model as the preferences.** `UserData` gains `lists` and `notes`;
handlers read them from the context as of the turn's start and ask for
changes (`ListChange`); the engine applies them after an answer and saves
only when the data changed, in one transaction. A classifier's guess never
writes a list or a note. Without the `knowledge` feature, `user.toml` holds
them (`[[list]]`, `[[list.item]]`, `[[note]]`), as it holds the rest.

**Caps**, in `talos_core::user`: 50 lists, 200 items a list, 120 characters
an item, 200 notes, 500 characters a note. Whole-data rewrites stay small
under them (a full set is some 10 000 rows).

## Consequences

- One set of lists and notes per installation, shared by every
  conversation, like the preferences (ruling 10).
- The whole user data is rewritten on a change; with the caps that is
  milliseconds on an SD card, and it keeps "one transaction, old or new"
  trivially true. A finer-grained write is possible later without a schema
  change.
- Future changes to the user tables bump `user_schema_version` only.

## Alternatives considered

- **Bumping `schema_version`**: every pack would need rebuilding for a
  change to tables packs do not have.
- **A separate `lists.db`**: a second file to migrate, back up and keep
  consistent with the first, for no gain.
- **Lists as taught claims** (`teach`'s `claim` table): claims are facts
  with provenance and confidence, not ordered, editable items.
