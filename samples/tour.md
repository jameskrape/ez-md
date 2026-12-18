# Moving search to SQLite FTS5

The search service is a **second database** we run for one feature. Notes
already live in SQLite, so the plan is to index them *where they are* with
`fts5` and retire the separate cluster. See the
[FTS5 docs](https://www.sqlite.org/fts5.html) for the tokenizer options.

## Plan

- [x] Prototype the index on a copy of production
- [x] Compare ranking against the current results
- [ ] Backfill in batches of 10,000 rows
- [ ] Switch reads behind a flag, then remove the old client

> Measure before switching. If the p95 does not hold, we stop here and keep
> the cluster.

## The index

```sql
CREATE VIRTUAL TABLE notes_fts USING fts5(
  title, body,
  content = 'notes', content_rowid = 'id',
  tokenize = 'porter unicode61'
);
```

## Numbers from the prototype

| Query             | Old cluster | FTS5  |
|-------------------|-------------|-------|
| Single word       | 38 ms       | 4 ms  |
| Phrase            | 52 ms       | 7 ms  |
| Prefix (`deplo*`) | 61 ms       | 11 ms |

Ranking matched on 94 of 100 sampled queries; the six misses were all
stemming, and `porter` fixes four of them.

---

### Rollback

1. Flip `search.backend` back to `cluster`
2. Leave the FTS table in place; it costs only disk
3. Write down what broke before trying again
