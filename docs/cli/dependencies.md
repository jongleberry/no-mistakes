# `no-mistakes dependencies`

Find files and module nodes that the input files depend on.

When Playwright project discovery is incomplete, JSON reports include an
`unresolved-playwright-projects` diagnostic for the affected config. Known
edges remain visible. Route and selector relationships may be missing.
Import-only queries are unaffected.

With `--relationship assertion-owner --symbols`, a helper such as
`function run(cb, result = cb()) {}` projects `run(verify)` to `verify`.
Passing `null` as the second argument bypasses the call.

Literal dynamic imports resolve relative paths, workspace wildcard `exports`,
and package `#imports` through the prepared visible resolver catalog, including
inside test callbacks and `Promise.all`. Both `import` and `import-dynamic`
follow these targets without requiring `workspace`; adding `workspace` also
records `workspace` edges. Reverse `dependents` and `related` queries
use the same edges. Computed specifiers remain unresolved and are not guessed.

`DependencyBoundOptions` is the public Node type for the two candidate filters.

Without `--tsconfig`, the resolver uses the config that owns each importing
file among the discovered configs; otherwise the root tsconfig. Referenced
workspace projects that are discovered participate. `--tsconfig <FILE>`
instead forces one config across the request; use it to reproduce a legacy
single-config result or to debug an alias.

TypeScript `paths` keys follow compiler precedence: an exact match wins;
otherwise the matching wildcard with the longest prefix before `*` wins.
Declaration order breaks equal-prefix ties, and fallback proceeds only through
the winning key's replacement array. A missing target does not fall through to
a less-specific key.

JSON and YAML reports include stable `diagnostics` plus `tsconfig_provenance`
for requested entry files. Invalid automatic configs warn and fall back
conservatively; an invalid explicit `--tsconfig` remains an error.

`FILE#SYMBOL` is meaningful for `--relationship call`, where it selects the
callable instead of the whole file. For other relationships, symbol filtering
is for [`dependents`](dependents.md), including its deprecated
[`related`](related.md) compatibility alias.

Node API: `dependencies(options)`.
