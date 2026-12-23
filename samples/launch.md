# Launch checklist

Version 2.4 goes out this week. The notes below are the whole plan for launch day.

| Task | Owner | Due |
|---|---|---|
| Changelog | Ana | Wed |
| Smoke test |  |  |
| Publish | Raj | Fri |

- [x] Freeze the branch
- [ ] Tag the build
- [ ] Post the announcement

```sh
git tag v2.4.0 && git push --tags
```

## Rollback

- Revert the tag and rebuild from 2.3.2
- Post a note in the release channel
