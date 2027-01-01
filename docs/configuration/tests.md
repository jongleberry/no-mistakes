# Tests And Selectors

A Vitest config can run from a package directory even when the plan starts at
the repository root. `tests.vitest.workingDirectories` maps listed config paths to
existing folders inside the root. A leading `./` has no effect. Mappings require
explicit paths because a glob can select configs in different packages.
For mapped configs, discovery starts in the working directory. A relative
`test.root` starts there too. An absolute root stays fixed. Test patterns,
additional suites, setup files and string project entries follow the resulting
project root. Each discovered project config keeps its own folder as the
base for its settings. Literal braces in config paths are allowed. Config
imports still resolve from the config file. Unmapped configs keep their
existing discovery behavior and run from the repository root.
Comparisons with earlier revisions do not require old folders to exist today.

Runner and project boundaries give each test a context. Selectors connect tests
to source changes even when imports alone cannot explain the relationship.

A complete check warns for each positive test pattern that matches no
visible file. For example, a matching `src/**/*.test.ts` cannot hide a stale
`old/**/*.test.ts` in the same project. An exclude that removes every match
does not trigger this warning. Test selection and the exit status stay the same.

When `integration-test-no-mocks` or `test-no-unmocked-dynamic-imports`
selects a Bun or Vitest project, the rule also checks what remains after
exclusions. If nothing remains, the warning names the rule and project.
If pattern warnings already explain why no include matched, the rule
does not repeat them.

Vitest include warnings follow test planning. With only
`src/nested/a.test.ts`, `src/*.test.ts` warns because Vitest keeps `*` in
one directory. A rule can still select that file. An unclosed group gets
a syntax warning instead of a missing-file warning.

Node projects declare their test files through include patterns. Bun projects
can use a configured Bun TOML file to scope tests and preload dependencies.
Neither runner is selected by an import alone.

Jest `projects` are read as Jest reads them, so a plan does not silently lose the
tests of a project that Jest would run. As in Jest, the list is expanded once: the
`projects` of a config that is itself listed as a project are ignored, and the
plan warns, because the tests that only those projects name are not planned. One
value Jest reads from the folder it is started in, a relative inline `rootDir`, is found
by looking for the folder, because a plan cannot know where Jest will start. The
parent's `rootDir` is tried first, so a value that exists everywhere, such as `.`,
keeps the meaning plans have always given it. The plan also warns when an inline
`rootDir` names no folder with a file, and when a selected config's printed
command cannot run it from the plan root, so neither is mistaken for a complete
plan.

A supported Playwright matcher can confirm inclusion in a mixed list. An
unknown exclusion makes the remaining selection provisional.

Playwright `baseURL` and `testIdAttribute` decide route and selector
attribution, so they are read statically. A spread only hides a setting when
it can hold that setting's key: a conditional or static object spread whose
keys are all foreign, such as `...(process.env.CI ? { launchOptions: { slowMo:
50 } } : {})`, keeps the root value, however opaque its values are. The
condition of such a spread must be a plain read: `||`, `??` and a computed
read such as `process.env["CI"]` leave the setting unknown. So do a spread
that calls a helper, a condition that is a call, a computed key, or a branch
that holds the key itself. When such a spread can supply `baseURL`, an
absolute URL that the config file writes for it stays an origin of the app, so
a spec that opens it gets a warning when it loses its match. The URL can be in
the spread itself, in the arguments of its call, or behind a top-level `const`.
An imported object and the body of a `function` declaration are not read: a
spec can lose its match to a URL there without a warning.
[`playwright check`](../cli/playwright-check.md#settings-that-cannot-be-read)
and test plans warn about an unknown setting only when it costs a match.

Playwright discovery rejects an effective `testDir` getter, setter, method
or unresolved expression such as `getDirectory()`. A later opaque spread
cannot prove that the invalid directory was replaced. A known override
can. Only projects that inherit the root directory depend on its value,
including the default project when the list is empty.

An invalid glob in `tests.playwright.testInclude` or `tests.playwright.testExclude`
stops configuration loading with exit 2 and names the file, line, and option.
A mistyped glob could never match, so dropping it would silently exclude or
include the wrong files in queue analysis and Playwright test discovery.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/tests.md)

## Go

An explicit Go build context limits graph edges, Go test discovery, and Go
fallback checks to the target OS, architecture and tags. This keeps imports and
tests from incompatible files out of impact queries and plans regardless of the
host. When a comparison revision is given with `--base`, or a unified diff is given
with `--diff`, `--diff-stdin`, or `--diff-command`, a file that only became
excluded by that edit still triggers Go fallback; bare `--changed-file` runs
evaluate only current constraints. Workspace membership can extend the module
list with the root workspace's local members. Unlisted sibling modules stay out
of scope.

## Swift

An explicit Swift toolchain version selects the same version-specific
`Package@swift-X.Y.swift` manifest that SwiftPM loads, so targets, local
package dependencies, test targets, and rules match the active toolchain.
If a configured folder has no usable manifest, graph queries and Swift test
plans name the skipped folder. Results for the other packages remain available.

Registry IDs, escaped strings and literal prerelease identifiers in a changed
package dependency can be checked without running Swift. A computed identifier
still leaves the dependency uncertain and can trigger a full test run.

A manifest is Swift code, so a name or a path in it can depend on the machine.
`"Core" + suffix` is not `Core`: a plan that used the part it can read would run
the tests of the wrong target and miss the right ones without a word. Such a
name or path is left out, and a warning gives its line. When only the name of a
product is computed, its package is still known, so an `import` in the source
finds the module there.

## Python test commands

Set `tests.python.runner` to choose the command used by test plans and direct
targets. Use `pytest` to run files with pytest, `unittest` to run standard
library test cases, or `django` to initialize Django before running tests.
For `django`, set `tests.python.settingsModule` to the dotted settings module
importable from the package directory.

Omitting the runner keeps the existing filename convention. Tests importing
`django.test` warn when the inferred command runs unittest or when it runs
pytest without apparent Django setup.

Declared HTTP clients connect application requests to server routes in
both dependency queries and server caller reports. An explicit function
declaration can identify an imported request function, and a method
argument can distinguish reads from writes through the same helper.
