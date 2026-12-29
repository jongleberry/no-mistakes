# `config-path-references`

Validates path strings stored inside structured YAML or JSON config files.
`keys` reads dotted string or string-array fields. `presets` extract the
required path fields for well-known configs; interpretation of ignore patterns
depends on the preset field. For example, Oxlint `overrides[].files` entries
without unescaped `*`, `?`, or `{` are checked as path references, including a
leading `!` string; entries with those unescaped glob characters are skipped.
Backslash-escaped characters such as `\*` are treated as literal path
characters and checked. For Knip, a trailing `!` production marker is removed
from workspace `entry` and `project` paths before required-path validation;
leading-negation selectors remain ignored.

## Why and when

Use this rule when configuration can name files, directories, or globs that must
continue to resolve as a repository evolves.

## What it catches

It catches missing literal paths, unmatched required globs, invalid structured
config, and stale paths extracted by the selected built-in presets. In a Git
worktree, existence is checked against the request's tracked inventory,
including files under built-in source skip directories such as `fixtures/`;
untracked files do not satisfy a reference. Outside Git, the rule uses the
ignore-aware visible inventory. Preset configs under those skip directories are
not scanned.

The `no-mistakes` preset requires literal runner config files. Vitest, Jest,
Bun and Playwright can also discover configs through patterns such as
`packages/[ab]/vitest.config.ts`. A complete check warns once when a pattern
matches nothing. The preset leaves that warning to runner discovery.

The pnpm preset checks paths such as `pnpm --filter ./apps/web`. pnpm
prints "No projects matched the filters" and exits 0 when the folder was renamed, so the CI step passes without
building or testing anything. A selector such as `./apps/${{ matrix.app }}` names a
folder that only the run knows. It gives an advisory, because a silent skip would
look like a passed check. The same holds for a missing folder after `cd apps` or
`pnpm -C apps`: pnpm 11 and pnpm 12 read the selector from different folders there.

## Valid example

`paths.requiredFiles: ["existing.json"]` passes when `existing.json` exists
relative to the selected base directory; a preset passes when every required
extracted path exists.

```yaml
# config/app.yml
paths:
  requiredFiles:
    - existing.json

# config/existing.json
{}
```

## Counterexample

`config/app.yml` contains `paths.requiredFiles: ["missing.json"]`, and
`config/missing.json` does not exist.

```yaml
# config/app.yml
paths:
  requiredFiles:
    - missing.json
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/config-path-references.md).
