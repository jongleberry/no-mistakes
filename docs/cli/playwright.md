# `no-mistakes playwright`

Browser coverage depends on the relationship between application behavior and
assertions. The reports connect tests to routes, selectors and network calls.

Only confirmed selections count toward coverage. An uncertain match can
still identify a candidate for a test run.

If an inline project inherits an unknown directory, the standalone report
identifies `testDir`. Diagnostics distinguish writes, calls that may mutate
the configuration and later arguments that may override it.

Named reports can exclude a config only when its name is known to differ.
A custom wrapper can change that name or supply one at runtime.

| Topic | Outcome |
| --- | --- |
| [playwright check](playwright-check.md) | Coverage checks reveal routes and selectors that lack expected test evidence. |
| [playwright edges](playwright-edges.md) | Graph edges connect Playwright tests to routes and selectors, exposing the evidence behind coverage and impact reports. |
| [playwright related](playwright-related.md) | Route and component changes can affect browser tests that never import the source file. |
| [playwright tests](playwright-tests.md) | Each test groups its route, selector and fetch assertions. |

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/playwright.md)
