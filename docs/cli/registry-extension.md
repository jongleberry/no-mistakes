# `no-mistakes registry-extension`

Summarize the repeated "register an entry" shape used in a registry file so you
can add a new entry that follows the same pattern.

## Heuristics and limits

Mixed-shape files report the dominant shape and mention the others in `notes`;
nothing is silently dropped. `confidence` is `high` when every entry resolves to
an import, otherwise `medium`. A file with no repeated pattern reports
`patternKind: "none"` with `confidence: "low"` and empty `entries`. Aliased
imports are matched by local name and reported via their imported symbol +
source; dynamic-import registrants (`() => import("./x")`) get
`kind: "dynamic"`, omit `symbol`, and set `local` to `""`.

Known heuristic gaps (best-effort): namespace-imported factory calls
(`registry.register(plugins.makeFoo())`) may not resolve to an import; entries
wrapped in a local helper (`registry.register(makeEntry(Foo))`) can misattribute
the registrant; and the generated `template` placeholder is approximate for
namespace-import constructors.

Node API: `registryExtension(options)`.
