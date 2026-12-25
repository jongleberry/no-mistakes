# `structured-config-policy`

Requires or bans dotted keys in structured YAML or JSON config files, and can
assert simple value shapes for selected keys.

```yaml
rules:
  - rule: structured-config-policy
    scope: repository
    options:
      policies:
        - files: [app.yml]
          requiredKeys: [runtime.version]
          bannedKeys: [legacy.enabled]
          valueAssertions:
            - key: runtime.enabled
              kind: boolean
```

Supported assertion kinds are `boolean`, `positive-number`, `string-array`,
`record-of-boolean`, `string-prefix`, `string-glob`, `not-single-file`, `equals`,
`equals-file`, `object-shape`, and `ancestor-override-subset`. JSON and JSONC
files (`.json`, `.jsonc`) are parsed with comment support; YAML is used for other
extensions. A file that cannot be parsed is a finding, not a silent skip.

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
matches. An existing dotted `key` condition keeps its meaning: it splits on `.`
and requires a non-empty array or non-empty string. To match a key that contains
literal `.` or wildcard characters (such as `"./*"` in `package.json` `exports`),
use `keyPath` with an array of literal key segments instead of `key`. Add
`kind: object` to require that the selected key is present with an object value
(including `{}`). Setting both `key` and `keyPath`, omitting both, or passing an
unrecognized `kind` is a configuration error.

```yaml
# Partial: under the rule's `options`
policies:
  - files: ["packages/*/package.json"]
    when:
      - keyPath: [exports, "./*"]
        kind: object
    requiredKeys: [publishConfig.access]
```

### Assertion errors

Every assertion needs a `kind`, and every kind except
`ancestor-override-subset` needs `key` or `keyPath`. `ancestor-override-subset`
compares whole override blocks, so it takes no selector. An assertion that
breaks either rule stops the run with exit code 2 before any file is checked.
The error names the config file, the entry, such as
`options.policies[0].valueAssertions[1]`, and the problem.

| Error | Meaning | Fix |
| --- | --- | --- |
| ``unknown variant `boolish`, expected one of …`` | `kind` is misspelled | Use one of the listed values |
| ``requires `kind`, one of …`` | the assertion has no `kind` | Add one, or remove the assertion |
| ``requires `key` or a non-empty `keyPath` `` | the assertion selects no value | Add the selector, or remove the assertion |

`fromKey` and `fromKeyPath` name the value in the `equals-file` comparison file.
They do not replace `key` or `keyPath`.

### Keys that contain a dot

A dotted string splits on `.`, so `a.b` always means key `b` inside key `a`.
To name a key that contains `.`, list the literal keys. Each entry is one key:
`[]` and digits are ordinary names there, not wildcards or indexes.

| Option | Dotted form | Literal form |
| --- | --- | --- |
| assertion | `key` | `keyPath: [exports, "./a"]` |
| `equals-file` source | `fromKey` | `fromKeyPath: [exports, "./a"]` |
| `object-shape` | `requiredKeys` | `requiredKeyPaths: [["a.b"]]` |
| `object-shape` | `forbiddenKeys` | `forbiddenKeyPaths: [["a.b"]]` |
| `object-shape` | `requiredValues` | `requiredValuePaths: [{keyPath: ["a.b"], value: 1}]` |
| policy | `requiredKeys` | `requiredKeyPaths: [[exports, "./a"]]` |
| policy | `bannedKeys` | `bannedKeyPaths: [[exports, "a.b"]]` |

Setting both `key` and `keyPath` or both `fromKey` and `fromKeyPath`, setting
`keyPath` on `ancestor-override-subset`, listing an empty literal path, or
omitting `value` from a `requiredValuePaths` entry is a configuration error.
`value: null` asks for a null value. Findings print a literal path as
`["exports", "./a"]`.

In `requiredKeys`, `forbiddenKeys`, `requiredValues`, and `bannedKeys`, a name
with an empty segment (`./a`, `.`, `a..b`) is read as a dotted path first and,
when that path is absent, as one literal key. So this passes on
`{"exports": {"./a": null}}`:

```yaml
# Partial: in a `policies` entry
valueAssertions:
  - key: exports
    kind: object-shape
    requiredValues:
      "./a": null
```

A name without an empty segment, such as `a.b`, is only ever a path. `key` and
`fromKey` have no literal fallback; use `keyPath` and `fromKeyPath`. The key
names `extendsKey`, `overridesKey`, and `rulesKey` are dotted paths at the top
of a config and have no literal form. Inside an override entry, `filesKey`,
`excludeFilesKey`, and `rulesKey` are already literal.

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
Single-star globs do not cross `/`. Extra nested rules are allowed. Key names
default to `extends`, `overrides`, `files`, `excludeFiles`, and `rules`, and can
be overridden with `extendsKey`, `overridesKey`, `filesKey`, `excludeFilesKey`,
and `rulesKey`.

```yaml
# Partial: under the rule's `options`
policies:
  - files: [.oxlintrc.json]
    valueAssertions:
      - key: rules.no-restricted-properties.[]
        kind: object-shape
        match: any
        requiredKeys: [message]
        forbiddenKeys: [object]
        requiredValues:
          property: bind
  - files: ["**/.oxlintrc.json"]
    when:
      - key: extends
    valueAssertions:
      - kind: ancestor-override-subset
      - key: plugins
        kind: equals-file
        file: .oxlintrc.json
        fromKey: plugins
  - files: [globs.yml]
    valueAssertions:
      - key: overrides.[].files.[]
        kind: string-prefix
        prefix: "**/"
      - key: overrides.[].files.[]
        kind: not-single-file
      - key: rules.[]
        kind: object-shape
        requiredValues:
          severity: error
```

Counterexample: a config file omits a required key, still contains a banned
legacy key, uses a string where a boolean is required, contains a single-file
entry where a glob is required, has a nested rule object with the wrong
severity, is invalid JSONC/YAML, or extends an ancestor whose path-scoped
override no longer matches after rebasing without restating those rules.

Fix: add the required key, remove the banned key, update the value to match the
configured assertion, make one array entry satisfy `match: any`, restate lost
ancestor override rules on the nested top-level `rules` object, or narrow the
file glob to the configs where the policy applies. Repair parse errors so the
file is valid JSONC or YAML.

Suppression: use `no-mistakes` suppression directives. Findings report
line 1 and name the line of the value in the message, so prefer file-level suppression
for generated config files. An `equals-file` finding names no line when either
file lacks a selected value or a list entry before the end.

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

## Options and defaults

Omitting `policies` or supplying an empty list selects no checks. Each policy may
set `files`, `requiredKeys`, `bannedKeys`, `requiredKeyPaths`, `bannedKeyPaths`,
and `valueAssertions`; assertions
support `boolean`, `positive-number`, `string-array`, `record-of-boolean`,
`string-prefix`, `string-glob`, `not-single-file`, `equals`, `equals-file`,
`object-shape`, and `ancestor-override-subset`. Array `match` defaults to `all`; `when` is optional and each entry specifies
either `key` (dotted path) or `keyPath` (array of literal key segments) plus an
optional `kind: object` (omitted requires a non-empty string or non-empty array).
`ancestor-override-subset` key names default to `extends`,
`overrides`, `files`, `excludeFiles`, and `rules`.

Unknown fields in `policies` entries and their `valueAssertions` or `when`
entries are configuration errors. So is `kind: equals` without a `value`, or with
`value: null`; to require a null value, use `requiredValuePaths` on
`object-shape`.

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

## Fix

Repair the file's syntax or value shape, add the required key, remove the
banned legacy key, restate lost ancestor override rules, or narrow the policy
glob to its intended configs.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` is accepted: `check` emits an analysis warning (requested effort low; effective effort max because this rule has no low implementation) and runs the rule at `max`.

### Unanalyzable inputs

Upgrade note: in-scope files that cannot be read as UTF-8 now fail `check`
under the default `unanalyzable: report` instead of silently passing. Fix or exclude those inputs, or set
`options.unanalyzable: advise` or `ignore` to restore the previous successful
exit status for uncertainty alone. Independent definite findings still fail
under every policy.

Selected files that cannot be read as UTF-8 produce an `unanalyzable`
diagnostic instead of silently passing. Restore read access or repair the
encoding so the rule can verify the file. The shared `options.unanalyzable`
setting inherits the repository policy: `report` (the default) fails,
`advise` emits non-failing advice, and `ignore` omits uncertainty. Definite
violations remain failures under every policy, including when `effort: low`
falls back to `max`.

Configured scope, includes, excludes, and rule-specific exemptions still
select the inputs. Suppressions apply to both channels. Directives retained
in an invalid UTF-8 read error on a selected file are not reinterpreted as
analyzable code. Equals-file targets and ancestor-override documents are
decoded lossily and compared, so a value next to a stray byte is still
checked. A secondary document that cannot be read for any other reason is
still reported as missing. Rule-level custom messages apply to these
diagnostics.

Structured-data parse errors and invalid YAML merge values remain definite
findings under every policy. Source read failures and YAML `<<` keys whose
source location cannot be matched are routed as uncertainty through
`options.unanalyzable`; the rule never treats an unavailable document or an
uncertain mapping as an absent optional config key.

## Suppression

Use a top-of-file `no-mistakes-disable-file structured-config-policy` directive
for generated config that cannot be edited. Ordinary findings report line 1.
A failed merge reports the line of its merge key when the source location is known. For a line-specific
suppression, place `no-mistakes-disable-next-line structured-config-policy`
immediately above that key.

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
