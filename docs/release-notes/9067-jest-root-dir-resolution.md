---
section: checks
---

### Jest `<rootDir>` resolves against the config's `rootDir`

[`test-no-unmocked-dynamic-imports`](../rules/test-no-unmocked-dynamic-imports.md):
`<rootDir>` in a Jest config's `testMatch` and setup files now resolves
against the config's literal `rootDir` instead of the config file's folder,
including the `__dirname` and `path.join`/`path.resolve` forms in both module
systems and `jest.config.json`. Each object written inline in `projects`
reads against its own `rootDir`, or the config file's folder when it writes
none. Tests that Jest runs through such a pattern are newly checked, so
`check` can go from exit 0 to exit 1; tests outside the `rootDir` folder are
no longer checked, as Jest does not run them. A `rootDir` that cannot be
read is never guessed: the config is not used at all, and it follows the
shared `unanalyzable` policy when a matcher or setup file uses `<rootDir>`.
Write `rootDir` as a literal string.
