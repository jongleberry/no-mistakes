# `structured-config-policy`

Requires or bans dotted keys in structured YAML or JSON config files, and can
assert simple value shapes for selected keys.

Supported assertion kinds are `boolean`, `positive-number`, `string-array`,
`record-of-boolean`, `string-prefix`, `string-glob`, `not-single-file`, `equals`,
`equals-file`, `object-shape`, and `ancestor-override-subset`. JSON and JSONC
files (`.json`, `.jsonc`) are parsed with comment support; YAML is used for other
extensions. A file that cannot be parsed is a finding, not a silent skip.

Every assertion needs a `kind`, and every kind except
`ancestor-override-subset` needs `key` or `keyPath`. An unknown or missing
`kind`, or a missing selector, is a configuration error that stops the run.

Selectors are dotted paths; use numeric parts for array indexes and `[]` to apply
an assertion to every array entry. On `[]` selectors, `match: all` (default)
requires every entry to satisfy the assertion; `match: any` requires at least one
entry in each parent array. Missing parent keys are skipped for `match: any`, so
an override that never mentions a rule is not a failure. A parent key that is
present but not an array still fails `match: any`. `not-single-file` strips a
leading `**/` before looking for glob wildcards, so `**/exact/file.ts` is still
a single-file entry.

`object-shape` accepts `requiredKeys`, `forbiddenKeys`, and `requiredValues`.
`equals-file` compares a key to the same (or `fromKey`) value in another file
relative to the repository root, using the same selectors as other assertions.
The comparison file must stay inside the repository root after normalization;
parse errors are reported on that referenced file. `when` skips the rest of a policy for a file unless each listed condition
matches. By default, a dotted `key` condition requires a non-empty array or
non-empty string. A `when` condition can also name an explicit literal key path
so keys containing `.` or wildcard characters such as `./*` are matched
literally, and can require that the value is an object.

Keys that contain a dot, such as the subpaths in `package.json` `exports`, can
be asserted as literal key lists. A dotted string keeps meaning a path, because
a file with a literal `"a.b"` key does not satisfy a rule that asks for `b`
inside `a`. Only a name that cannot be a useful path, such as `./a`, is also
looked up as one key.

`ancestor-override-subset` follows local `extends` chains (a string or an array
of strings) relative to the declaring file, including dot-prefixed same-directory
configs such as `.oxlintrc.base.json`. Package specifiers are skipped; blank,
non-string, drive-qualified, UNC, and absolute local paths are findings.
Cycles, unresolvable paths, and paths that leave the canonical repository root
are findings. Parse errors are reported on the ancestor file. After a nested
config becomes the resolution root, ancestor override `files` globs are matched
per in-scope inventory child under that nested directory, including files
excluded by a config-only rule `include`. `excludeFiles` is honored. An override
that matched a child relative to the ancestor directory but no longer matches
that child relative to the nested directory is lost: its effective, ordered
rules must be a value-equal subset of the nested config's top-level `rules`.
Sibling-relative globs such as `../app/**/*.ts` are supported. Overrides whose
globs still match after rebasing, and nested directories with no inventory
children, are ignored. Invalid override shapes and globs are findings.
Ancestor `extends` walks stop at depth 64 or 256 occurrences, and either limit
is a finding.
Single-star globs do not cross `/`. Extra nested rules are allowed.

Counterexample: a config file omits a required key, still contains a banned
legacy key, uses a string where a boolean is required, contains a single-file
entry where a glob is required, has a nested rule object with the wrong
severity, is invalid JSONC/YAML, or extends an ancestor whose path-scoped
override no longer matches after rebasing without restating those rules.

## Why and when

Use this rule when configuration files are an API between tools and need
required keys, forbidden legacy keys, or stable value shapes enforced in CI.
Use `ancestor-override-subset` when nested configs extend a parent and must
keep path-scoped ancestor rules after override globs rebase to the nested
directory.

## What it catches/requires

Each policy applies its key and value assertions to matching JSON, JSONC, or
YAML files. Invalid syntax, wrong scalar shapes, missing required keys, failed
cross-file equality checks, and lost ancestor override rules that are not
restated on the nested config are findings.

## Valid example

```yaml
# app.yml
runtime:
  version: "1"
  enabled: true
```

With `runtime.version` present and `runtime.enabled` a boolean, this file
satisfies the policy.

## Counterexample

```yaml
# app.yml
runtime:
  version: "1"
  enabled: "yes"
```

A nested `.oxlintrc.json` that extends a parent with a path-scoped override but
omits those rules after the override glob no longer matches from the nested
directory also fails `ancestor-override-subset`.

## Limitations

YAML 1.1 merge keys (`<<: *anchor`) are expanded after `serde_yaml` parses the
file. The anchored mapping is copied into its parent. A key already written on
the parent wins. When `<<` is a sequence, an earlier mapping wins over a later
one. A banned key that exists only after that copy is a finding. A required
key that exists only after that copy is present.

```yaml
# config/app.yml
defaults: &defaults
  legacy:
    enabled: true
runtime:
  <<: *defaults
```

With `bannedKeys: [runtime.legacy.enabled]`, the file above is a finding.
`runtime.legacy.enabled` is `true` after the merge.

A merge inside a merged mapping is expanded too: the inner mapping's keys are
copied into the merged mapping, and then into the parent, with the parent's own
keys winning. A merge value that is not a mapping, and not a sequence of
mappings, cannot be applied. A scalar, or a scalar item in a sequence, is not
dropped. The rule reports a merge that cannot be applied at the original
`<<` key, including keys in flow mappings and anchored mappings that are
aliased elsewhere. The finding uses `failed to apply YAML merge keys`.
`options.unanalyzable` does not change that. If the parser cannot match a
decoded `<<` key to its source location, that mapping stays incomplete: the
rule routes the unlocated merge diagnostic at the start of the document through
`options.unanalyzable`, skips only checks that depend on unavailable keys in
that mapping, and still enforces independently known keys and assertions. A
source-classified quoted `"<<"` key is literal, as is a `<<` key in JSON or
JSONC; when the source location scan stops before classifying a quoted `"<<"`
key, that key is also treated as unanalyzable.

```yaml
# config/app.yml
label: &label plain
runtime:
  <<: *label
```

A bare alias is separate from a merge key. `enabled: *flag` is expanded by the
YAML parser, and the policy sees the value the alias points at.

## Related rules

[`config-path-references`](config-path-references.md) validates referenced
paths; [`no-mistakes-config`](no-mistakes-config.md) checks the analyzer's own
configuration contract.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/structured-config-policy.md).
