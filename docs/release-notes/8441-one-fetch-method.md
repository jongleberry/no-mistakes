---
section: breaking
---

### Unified `fetch()` HTTP method extraction changes reported methods and route links

`fetches`, `react analyze`, Playwright fetch rows, `server contracts`, and
route/HTTP graph analyses now share one `fetch()` method and `new Request()`
extractor:

- `fetches --format json` (`fetches()`), `react analyze` (`reactAnalyze()`,
  fetch strings `"<method> <path>"`), and Playwright reports
  (`fetchApis[].method` in `playwright check` / `playwrightCheck()`, and
  `"<method> <path>"` entries in `playwright tests` and `playwright related`)
  now normalize statically known methods to upper case (for example `"POST"`
  instead of `"post"`), read methods from local `const` bindings (for example
  `const M = "DELETE"` instead of falling back to `"GET"`), and report
  `"unknown"` (for example `unknown /api/x`) instead of `"GET"` when `fetch()`
  options cannot be read, a spread may set `method`, or `method` is not a closed
  static value. Duplicate keys in `fetches` reflect the normalized method.
- `fetch(new Request("/api/x", ...))` and local `const req = new Request(...)`
  now resolve both the URL and method, so `fetches`, `react analyze`,
  Playwright reports, `server contracts`, and graph links can include paths
  that were previously omitted.
- Graph output (`dependencies`, `dependents`, `tests plan`): route edges
  already matched by path across all methods, and cross-language HTTP edges
  already matched every method when the method was unknown (`*`); cross-project
  HTTP edges from configured `httpClientHelpers` (which previously defaulted
  unreadable options to `"GET"`) now match handlers of every HTTP method on
  that path when the method is `"unknown"` (or `"*"`), and both HTTP edge paths
  now link local `const` methods and `new Request(...)` calls to their resolved
  method.
- `server contracts` (`serverContracts()`) can newly report query-parameter
  mismatches when a local `const` method, `new Request(...)`, or
  spread-before-method resolves to a method or route whose handler lacks a
  query parameter. For an unknown-method `fetch()`, it reports a definite
  mismatch only when every route matching that path lacks the query parameter,
  and lists method-dependent parameters in the new optional `unjudged` array
  (`reason: "unknown-fetch-method"`).
