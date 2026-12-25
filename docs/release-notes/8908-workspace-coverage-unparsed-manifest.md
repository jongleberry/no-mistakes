---
section: checks
---

### Workspace coverage reports a manifest it cannot parse

[`package-json-workspace-coverage`](../rules/package-json-workspace-coverage.md)
with `requireNamedPackage: true` reports a selected `package.json` that cannot
be parsed on the file, because its name and coverage cannot be judged. It was
skipped without a message.
