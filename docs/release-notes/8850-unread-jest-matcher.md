---
section: checks
---

### Unmocked dynamic imports report a Jest matcher that is not read

[Unmocked dynamic imports](../rules/test-no-unmocked-dynamic-imports.md) now
reports a Jest `testMatch` or `testRegex` that is not a literal pattern or a
list of literal patterns, or that is assigned (`config.testMatch = [...]`), so a
check that passes today can fail at the default `unanalyzable: report`. An
entry with `projects` reads a config when its `rootDir`, or without one its
folder, is inside a project root or contains one, and also when `rootDir` cannot
be read. An entry with `include` reports only a config that names setup files.

Write the patterns as a literal list in the config object, or set
`unanalyzable: advise`. The
[saved example](../../test-cases/rules/test-no-unmocked-dynamic-imports/fixture/computed-matcher)
holds a computed matcher.
