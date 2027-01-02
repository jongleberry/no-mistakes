# `no-mistakes playwright`

For cross-file navigation coverage, await a named helper directly in a test
arrow callback, including inside `test.describe`. Named re-exports, aliases
and single-source star barrels work. Use an unconditional literal `goto` on
the first page argument. A page object can use a constructor parameter property
or assign `this.page = page`. Call `await new Orders(page).open()` or
`const orders = new Orders(page); await orders.open()`. Keep the instance
local to that call. The calling line owns the edge. Re-export classes through
modules that only forward bindings. Keep page lifecycle calls such as
`page.close()` after the last visit.

Analyze Playwright route, selector, fetch, and assertion coverage.

In the app's Next.js config, export an object with `export default` or
`module.exports`, directly or through a `const` declared immediately before
the export. Use methods, function expressions or arrows for `redirects` and
`rewrites`. Return a literal array or group rewrites under `beforeFiles`,
`afterFiles` and `fallback`. Redirects and `beforeFiles` run before static
pages. An existing static page wins over an array or `afterFiles` rewrite.
A rule with `has` or `missing` can leave the source page reachable. Look for
warning messages in `nextConfigWarnings` (which also covers unreadable
`svelte.config.*` routing settings) before relying on a missing edge.
The automatic path accepts only unconditional, unchained paths made of
letters, digits, slashes, underscores and hyphens. Options such as `compress`
and `images` can coexist with these rules. An earlier pattern that could match
the source or a second rule that could remap the destination prevents automatic
resolution of that alias. Redirects run before rewrites. Use explicit project
`rewrites` for patterns or complex configs. Declared mappings take precedence.
An async `headers()` method and a literal `output: 'standalone'` preserve local
mappings. Static export and an unresolved output mode disable inference.

For a route builder, use a local `const` arrow with a template expression
body. Interpolate its parameters directly and pass string literals at the
call site, for example `page.goto(wing("silver"))`.

| Leaf command | Purpose |
| --- | --- |
| [`playwright check`](playwright-check.md) | Fail on uncovered configured routes/selectors or duplicate selectors. |
| [`playwright edges`](playwright-edges.md) | Print test-to-route and test-to-selector edges. |
| [`playwright related`](playwright-related.md) | Find tests related to route/component files. |
| [`playwright tests`](playwright-tests.md) | Print assertions grouped by test. |

Default exports wrapped in TypeScript `as` or `satisfies` now apply literal
`testDir`, `testMatch` and `projects` settings. Unreadable project lists in
these exports fail even without a strict plan option.

These standalone commands fail without a report if the selected config has a
`projects` list they cannot read, such as an imported array, a variable, a
factory call, or a spread entry. Earlier versions could exit successfully after
checking only the root directory. Inline arrays of project objects work even
when wrapped in parentheses or a TypeScript `as const` assertion. Aggregate
`check` records unresolved selection in `incomplete`.
When an inline project inherits an unknown directory, the standalone error
identifies `testDir`. Separate diagnostics explain when a write, a potentially
mutating call or a later config argument can invalidate the initializer.
A generator may yield the config to code that changes it. Keep the config
out of generator calls. Combine arguments only for a confirmed Playwright
`defineConfig` merge. Preserve separate helper parameters such as a mode
and expose static project settings when their effect is unknown.

A root object spread can supply or replace the project list. For example,
`{ projects: [{ testDir: "browser" }], ...{ projects: [{ testDir: "desktop" }] } }`
selects only desktop tests. A later unknown spread could replace the list,
so standalone reports reject that selection. A computed key or a write to a
spread binding can also obscure the list. A final explicit list restores it
when the effective test directory is known. If code later assigns
`config.projects` on the exported object, standalone reports flag the list
as unresolved because the initializer can describe obsolete projects.
A named report skips an unresolved config only when its name is known to
differ. Playwright's single-argument `defineConfig` preserves a literal name.
A custom wrapper can replace it, so an input named `mobile` could still be
a second `web` config at runtime. Single-config `check` rules still follow
wrapper factory chains to literal `projects` options, keeping wrapper
uncertainty where a config name selects among configs. A default export that points to an
unresolved import also leaves selection uncertain, even when the file
contains no local project list.
Adding a reporter leaves project selection intact. Writes to a parameter
or local variable that shadows a config binding leave the outer binding
intact too. Writes through an alias of the outer object still count,
including when a local helper changes a property on its argument.
Assignments, updates such as `profile.projects.length--`, deletion,
destructuring targets, array mutators and object mutation APIs can all
invalidate a static list. Passing a config or its members to an unknown
call also makes selection uncertain because the call may change them; a
read-only local or relative-imported validator whose body cannot write to or
escape the config does not count as a mutation.
Playwright's imported `defineConfig` remains a read under a local alias.
Standalone reports flag merged config arguments as unresolved because a
later argument can replace the first project's directory or list.
Changing an aliased reporter list leaves the project list intact. Read-only
array methods such as `at` and `slice` preserve a known list. Editing a
project returned by those methods still invalidates the list. Callback
methods such as `forEach` can still invalidate it when a callback mutates
an element or passes it to unknown code.
Standalone reports reject a project such as `{ ...getOptions() }` when
the spread might supply `testDir`. A literal directory after the spread
settles that project's directory.
A project can supply its own
`testDir` if a spread obscures the root directory. Accessors and opaque
spreads affecting `testMatch` or `testIgnore` make file matching uncertain. The coverage
report warns and keeps possible matches, including custom test extensions.
Only confirmed selections count toward coverage. A navigation in a file
selected solely by an unknown matcher appears in `possibleEdges` and the
route's `possibleTests`. A confirmed visit from a sibling project still counts.
An explicit `testInclude` selects files directly. Playwright projects still supply
base URLs and test-ID attributes for those files.

Fetch rows and fetch edges come from the modules that a route reaches. `.js`,
`.mjs` and `.cjs` files there may contain JSX. When one of these modules cannot
be read or parsed, all four commands list it in `incompleteFiles` (`file`,
`reason`, `message`) and warn on stderr, and the fetch calls behind it are
missing. Every other row is unaffected and the exit code does not change. The
field is left out when every file was read. `playwright related` lists such files
of the whole app, not only those behind the given files.

All four commands still exit 2 for a file that does not parse in two cases:

- The file is under the selector roots (by default the whole app package).
- Any route reaches the file, wherever it is, and a test uses a text locator that
  matches app text, such as `page.getByText("Save")`.

Leaving the file out would drop selectors or text links without a word. Fix the
file that the error names. In the first case `selectorExclude` can leave it out
instead. `check` with a Playwright rule is incomplete for such a file and exits 1.

Shared options: `--root`, `--config`, repeatable `--playwright-config`,
`--project`, `--app`, `--json`, `--assert-conditional-tests`,
`--allow-skipped-tests`, `--assert-unique-test-ids`,
and `--assert-unique-html-ids`.

`--project <NAME>` selects a top-level Playwright config name (or, for a
single unnamed config, a `projects[].name` inside it) — it does not select a
frontend app. `--app <NAME>` is the `.no-mistakes.yml` `projects:` key of the
frontend app to analyze and matches the Node `app` option. When the repository
configures more than one `type: nextjs` project, set
[`tests.playwright.apps.<project>.project`](../configuration/tests.md#multiple-frontend-apps)
so these commands know which app `--project` exercises; without it, an
ambiguous repository fails with an error naming the candidate apps instead of
guessing.

Config `testMatch` / `testIgnore` support string globs, RegExp literals, and mixed
arrays. Regexes match absolute file paths within the configured `testDir`.
See [static matcher recovery](../configuration/tests.md#playwright-file-matchers)
for the supported subset. Unknown matchers produce scoped warnings in aggregate
`check` and an optional `warnings` array in `playwright check --json`. The
standalone command exits 1 while selection is uncertain.
