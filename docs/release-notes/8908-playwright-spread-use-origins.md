---
section: test-plans
---

### App origins in a project spread are recorded

A spread that supplies a project's whole `use` now records the app origins it
spells out: a spec that opens such an absolute URL no longer loses its match
without a warning. The same holds for a direct `baseURL` written in a project
spread.
