# `version-pin-consistency`

Keep a version pin in a structured source file in lockstep with the same
version restated in other tracked files.

`sourceFile` is parsed as TOML when the path ends in `.toml`, JSON/JSONC when
it ends in `.json` or `.jsonc`, and YAML otherwise. Use the existing structured
parser for JSON/YAML; TOML is parsed with the `toml` crate.

`sourceKey` is a dotted path `section.key`. The key (everything after the
first `.`) may contain `:` and `/`, so ids such as
`tools.aqua:example-org/example-tool` resolve as `tools` then
`aqua:example-org/example-tool`. Nested maps are walked when the remainder is
itself dotted (`package.engines.node`). Configured paths are compared after
stripping a leading `./`.

Include and exclude globs apply: only `sourceFile` and anchors that remain in
the filtered tracked file list are checked or reported. The source pin may
still be read from disk to check remaining anchors. The rule is silent when
none of those files remain.

When an anchor remains selected but its source is outside the selected file
set, the rule still reads the configured source from disk. If that source is
missing, unreadable, or malformed, the rule reports an unanalyzable finding at
line 1 of each selected anchor by default. Set `options.unanalyzable` to
`advise` to receive non-failing advice, or `ignore` to suppress this
uncertainty. Restore the source file or correct its path/format to let the rule
compare the anchor. A valid source outside the selected set still supplies the
comparison pin; a definite anchor mismatch remains a failure under every
unanalyzable policy.

If a selected anchor itself cannot be read as UTF-8, the rule reports the read
error at line 1 of that anchor through the same `unanalyzable` policy. Restore
the anchor as readable UTF-8 text to resume the comparison.

Each `pattern` must contain exactly one capturing group. The captured text
must equal the string pin at `sourceKey`. Missing keys, non-string pins, and
invalid patterns are findings only when `sourceFile` is in the selected set.
A parsed source outside that set with those problems is not reported. Missing
captures and mismatches on a selected anchor are findings. A missing,
unreadable, or malformed source outside the set follows `options.unanalyzable`.

Counterexample: the source file pins `0.24.2` while an anchor still says
`0.24.1`.

```yaml
# .github/actions/setup-example-tool/action.yml
EXAMPLE_TOOL_VERSION: 0.24.1
```

```yaml
EXAMPLE_TOOL_VERSION: 0.24.2
```

## Why and when

Use this rule when one structured source owns a tool version and workflows,
actions, or docs repeat it as operational anchors.
If a selected anchor's source is unavailable outside the selected file set, the
rule cannot verify the pin and reports or advises at that anchor instead of
silently dropping it.

## What it catches/requires

The source key must resolve to a string pin and every included anchor's single
capture group must equal it. Missing keys, non-string pins, and invalid
patterns are findings only when `sourceFile` is in the selected set. A parsed
source outside that set with those problems is not reported. If a selected anchor depends on a missing,
unreadable, or malformed source that is outside the selected file set, that
uncertainty follows `options.unanalyzable` (`report` by default, `advise`, or
`ignore`). A selected anchor that cannot be read as UTF-8 follows the same
policy. A valid source outside the selected file set still supplies the
comparison pin, and definite mismatches always fail.

## Valid example

```toml
# .mise.toml
[tools]
"aqua:example-org/example-tool" = "0.24.2"
```

```yaml
# .github/actions/setup-example-tool/action.yml
EXAMPLE_TOOL_VERSION: 0.24.2
```

## Counterexample

The structured source says `0.24.2` while an anchor captures `0.24.1`.

```toml
# .mise.toml
[tools]
"aqua:example-org/example-tool" = "0.24.2"
```

```yaml
# .github/actions/setup-example-tool/action.yml
EXAMPLE_TOOL_VERSION: 0.24.1
```

## Related rules

[`test-no-dependency-pins`](test-no-dependency-pins.md) prevents tests from
hard-coding these versions; [`pnpm-release-age-policy`](pnpm-release-age-policy.md)
governs release-age exceptions.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/version-pin-consistency.md).
