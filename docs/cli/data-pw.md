# `no-mistakes data-pw`

Find every selector-attribute usage of a value (e.g. `data-pw="search-bar"`)
across component source files and test files.

The scanned attribute names come from `tests.playwright.selectors.testIds`
(e.g. `["data-testid", "data-pw"]`); override them with repeatable
`--attribute`. Source roots come from `tests.playwright.selectorRoots`; override
with repeatable `--scan`. `tests.playwright.selectorExclude` skips non-test
source files. Test files are filtered only by `tests.playwright.testExclude`.

Matching is regex-based on the literal `attribute="value"` form, so it catches
JSX attributes (`<div data-pw="x">`) and CSS attribute selectors
(`page.locator('[data-pw="x"]')`). Dynamic values (`data-pw={x}`) are skipped.
Implicit references such as `getByTestId('x')`, which do not spell out
`attribute="value"`, are intentionally **not** matched.

When neither `selectorRoots` nor `--scan` is configured, source scanning has no
subtree limit. It still skips dot-directories, `node_modules`, `target`,
`dist`, `build`, `coverage`, `filesystem.skipDirectories`, and non-source
files. `selectorInclude` and `selectorExclude` still filter source files.
Narrow the scan with `selectorRoots` or `--scan` when you only care about a
subtree.

Node API: `dataPw(options)`.
