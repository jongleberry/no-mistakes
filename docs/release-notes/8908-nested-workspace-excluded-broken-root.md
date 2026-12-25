---
section: checks
---

### Nested workspace coverage below an excluded broken root

[`package-json-nested-workspace-coverage`](../rules/package-json-nested-workspace-coverage.md):
when the rule entry's `exclude` names a broken root manifest, broken manifests
below it are reported again. The exclusion narrows only what is reported; the
roots are worked out from every file, so the coverage below an excluded broken
root no longer passes without a finding.
