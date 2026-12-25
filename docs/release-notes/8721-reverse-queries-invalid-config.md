---
section: breaking
---

### `importers`, `exports-of`, `dead-exports` and `call-sites` can fail on an invalid config

`importers`, `exports-of`, `dead-exports` and `call-sites`, and their Node API
forms (`importers()`, `exportsOf()`, `deadExports()`, `callSites()`, and the
matching `analyzeProject()` reports), now read the repository configuration
when tracked TS/JS files stand in a built-in skipped folder (`build`,
`coverage`, `dist`, `fixtures` or `target`) and an import may reach them. When
the configuration file cannot be parsed or fails validation, these queries now
exit non-zero (or reject) instead of exiting 0 and dropping skipped-folder
importers. Fix the configuration file (or pass a valid `config` in
`analyzeProject()`).
