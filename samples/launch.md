# Launch checklist

Version 2.4 goes out this week. The notes below are the whole plan for launch day, start to finish.

| Task | Owner | Due |
|---|---|---|
| Changelog | Ana | Wed |
| Smoke test |  |  |
| Publish | Raj | Fri |

Nothing ships until the smoke test passes.

```sh
git tag v2.4.0 && git push --tags
```

- [x] Freeze the branch
- [ ] Tag the build
- [ ] Post the announcement

## Rollback

- Revert the tag and rebuild from 2.3.2
- Post a note in the release channel
