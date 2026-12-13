<!-- cspell:ignore resx -->
# Categorized semantic changes

Configuration loading validates category names, globs, and ID rules. Every
nested rule and every category-level `id` needs at least one path. An explicit
`match` needs an `{id}` or `<id>` placeholder.

Each `id` declares either `fromPath` or `keysOf`. `fromPath` contains one `{id}`
capture and accepts an optional `separator` that replaces slashes in the
capture, so `a/b/value.json` can become `a.b.value`. Omitting `separator` keeps
the captured text, including existing dots and slashes. `keysOf` accepts a format
name or an options object.
`array` is a dotted object path or JSON pointer.
`idField` names a nonempty string ID in each entry. Any field change, including
metadata, changes that entry. Duplicate IDs or unparseable data are incomplete.

The canonical formats are `pnpm`, `npm`, `swift`, `nuget`, `json`, `strings`, and
`resx`. Swift accepts Package.resolved versions 1–3. NuGet identities include the
target framework. Apple strings support comments, escapes, and UTF-16 BOMs;
comment-only or key-order changes are ignored. Resx compares only `<data name>`
entries' `<value>` children; headers and metadata entries are ignored. IDs are
combined across rules and locale variants and reported once per category.
Key presence is merged across a category's files, so adding a new locale file whose
keys already exist in other locales reports those keys as `changed` rather than
`added` (and removing a locale file whose keys still exist in other locales
reports them as `changed` rather than `removed`).

`exclude` is scoped per category: excluding a path in one category prevents only
that category's rules from matching it. Another category whose `paths` match the
path still classifies and diffs it; if every matching category excludes it, or
no rule in a matching category can classify it, the changed path goes into
`unclassified` so `tests plan --changes` keeps its safety fallback active.
Changed paths matched by no category's `paths` (such as ordinary source files)
are recorded in `changedFiles` so `tests plan --changes` routes them through
the import graph. Category names `schemaVersion`, `complete`, `unclassified`,
`changedFiles`, and `reasons` are reserved for report metadata.

`tests` limits the test sources searched for each ID. `match` is a literal
substring template containing `{id}` or `<id>`; by default it searches for the
ID itself. All changed, added, and removed IDs participate. An unmatched ID
uses `fallback`, either a named framework full-suite trigger or `full-suite`.
An absent or unusable fallback selects the full suite. Matching borrows the
prepared session's test universe and source store.

By default (`assertPureJsonLoader: false`, or omitted), `changes diff` omits
`attributePaths` and `tests plan --changes` selects every test matching the
changed fixture (even if given a report carrying `attributePaths`).

Setting `assertPureJsonLoader: true` is an explicit user assertion — not
verified by static analysis of the loader implementation — that the configured
`match` loader (a complete literal call such as `loadFixture("{id}")`) returns
the parsed fixture JSON object unchanged, does not branch on or trigger side
effects based on any fixture content or raw file text beyond that returned
object, and does not expose any other view of the fixture (such as raw text,
byte length, or derived state). Only when you assert that contract should you
enable `assertPureJsonLoader: true`, allowing `changes diff` to record changed
JSON Pointers in `attributePaths` and `tests plan --changes` to narrow
selection to tests whose static reads overlap a changed path. If a loader
reshapes fields (for example, returning `{ label: String(raw.size) }`),
validates or hashes raw text, or has fixture-dependent side effects, leave
`assertPureJsonLoader` unset (`false`) so all matching fixture tests remain
selected. Even with `assertPureJsonLoader: true`, any non-literal loader call
or non-call reference to the loader or its module export in a file (namespace
import, renamed import, local re-binding, alias, passing as a value, re-export,
dynamic `import()`, or `require()`) invalidates the file's proof and keeps
every fixture test in that file selected. See
[semantic change reports](../cli/tests-plan.md#semantic-change-reports).

Without `--changes`, trigger behavior is unchanged. Missing, invalid,
incomplete, unknown-category or unclassified input always selects the full
suite, regardless of supersession. Semantic selections are combined with the
ordinary plan; they do not remove tests selected by other analysis.
