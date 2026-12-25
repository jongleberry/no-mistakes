---
section: breaking
---

### More parts of a Vitest config are reported when they cannot be read

With no change to the repository's configuration:

- `tests plan vitest` can select more tests. When `root` is not read, also through a base
  from a package, the plan includes tests in any folder that no project matches. Rules do
  not report such a test as unmapped, and with an unread base they judge no test of the
  config. An `include` list counts as not read when a later statement changes it, such as
  `include.push('checks/**')`.
- A command from `tests plan vitest` can name only tests that its config does not run,
  because a test in any folder is planned when `root` is not read. Vitest then finds no
  test file and exits 1, so a CI job can start to fail. Add `--passWithNoTests` to the
  command, or write `root` in a form that is read, such as `__dirname`.
- `check` can list a config with inline `projects` under `incomplete`, because Vitest
  resolves the `root` of each entry against the `root` of the config, and that one is
  not read. This happens when:
  - the config, or its `test`, spreads a config from a package or has a computed key;
  - the config sets a `root` that is not read, such as `process.cwd()`, and an entry has
    a relative `root`, such as `'.'`.

  Rules then do not report a test that such an entry can own as unmapped. Write a `root`
  that is read, such as `__dirname`, in the config, after any spread, or an absolute
  `root` in each entry. A relative `root` in an entry is not enough.
- `check` can report more, and `tests plan vitest` can select fewer tests, for a config
  that spreads a member of an object with imported presets, such as `...groups.unit` with
  `const groups = { ...presets }`. Its `include` is now read. Before, the default
  patterns of Vitest were used. They are still used when a statement changes the object,
  such as `groups.unit.include.push('packages/**/*.test.ts')`.
- `check` can list a config under `incomplete` because a statement changes a list
  that its `exclude` uses, such as `excluded.push('src/private/**')`. Rules then
  report nothing for the tests of that project. This includes a module that imports the
  list, changes it and exports it again. Write the list once, with every pattern in it.
- `check` can list a config under `incomplete` because its `include` uses a list that
  another module exports and then changes, such as `included.push('checks/**')`, also
  inside an exported object, such as `shared.include.push('checks/**')` with
  `test: { ...shared }`. Write that list once too. The same holds for a list of
  `projects` that another module exports and changes, such as `projects.push({ ... })`.
- `check` can list a `vitest.workspace.*` or `vitest.projects.*` file under `incomplete`
  because a statement changes a list that the `include` or `exclude` of an entry uses:
  `include.push('checks/**/*.test.ts')` next to
  `defineWorkspace([{ test: { name: 'unit', include } }])`. Such a file was read with the
  first value of the list. Write the list once there too.
- `tests plan playwright` can select a test that a Vitest config with an unread `root`
  only possibly owns, when Playwright finds its tests by file name.

Write the config in one of the
[forms that are read](../../plugins/no-mistakes/skills/no-mistakes/references/tests.md#vitest-config-forms).
