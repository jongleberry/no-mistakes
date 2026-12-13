# `no-mistakes playwright edges`

Print Playwright test-to-route and test-to-selector edges.

The JSON report separates confirmed `edges` from optional `possibleEdges`.
The latter remain available for test selection when a matcher is dynamic.
A confirmed copy of the same edge takes precedence.

This is a breaking change for scripts that use `edges` to select tests.
A spec selected only by an opaque matcher used to appear in `edges`.
It now appears in `possibleEdges`. Include both lists when scheduling tests.
Use only confirmed edges when measuring coverage.

```sh
no-mistakes playwright edges --json
```

Use this to inspect the coverage graph behind `playwright check` and targeted
test routing.

Shared Playwright options are documented in [`playwright`](playwright.md).

Node API: `playwrightEdges(options)`.
