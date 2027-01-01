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

## Options and defaults

`files` and `keys` select explicit config fields. `baseDir` defaults to
`config-file`, `allowGlobs` defaults to `false`, and `presets` selects the
documented config extractors. Empty selectors collect no explicit references.

```yaml
rules:
  - rule: config-path-references
    scope: repository
    options:
      files: [config/app.yml]
      keys: [paths.requiredFiles, paths.testGlobs]
      baseDir: config-file
      allowGlobs: true
```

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

| Preset                   | Files                                                                       | Required paths                                                                        |
| ------------------------ | --------------------------------------------------------------------------- | ------------------------------------------------------------------------------------- |
| `oxlintrc`               | `.oxlintrc.json` / `.oxlintrc.jsonc` (including nested)                     | relative `jsPlugins[].specifier`, non-glob `overrides.files`, `rules.*.baseline[][0]` |
| `knip`                   | `knip.json` / `knip.jsonc`                                                  | `workspaces.{name}.entry` and `.project`, prefixed by the workspace path unless `.`   |
| `dependabot`             | `.github/dependabot.yml` or `.github/dependabot.yaml`                                                    | `updates[].directory`                                                                 |
| `sgconfig`               | `sgconfig.yml` or `sgconfig.yaml`                                                              | `ruleDirs`                                                                            |
| `syncpack`               | `.syncpackrc.json`                                                          | `source` globs                                                                        |
| `coverage-rules`         | `.coverage-rules.yml` or `.coverage-rules.yaml`                                                       | `rules[].paths`                                                                       |
| `pnpm-workspace-filters` | any `.yml` or `.yaml` under `.github/workflows/` (including nested paths) and `.github/actions/**/action.{yml,yaml}` | folders in `pnpm --filter` selectors in shell commands                                 |
| `no-mistakes`            | root `.no-mistakes.{yaml,yml,json,jsonc}` and `.no-mistakes/` fragments     | schema-known project, test config, TestPlan trigger, and rule-option paths             |

Counterexample: `config/app.yml` contains `paths.requiredFiles:
["missing.json"]`, and `config/missing.json` does not exist. Or
`.github/dependabot.yml` lists `directory: /missing-app` when that folder is
absent.

Fix: create the referenced file, update the config value, or remove the stale
reference. JSON configs cannot use `no-mistakes-disable-file`; use rule-level
`exclude` instead.

The `pnpm-workspace-filters` preset reads the selectors of `--filter`,
`--filter-prod` and `-F`, followed by a space or `=`, quoted or not, also when a
YAML block-scalar command spans several lines. It checks the folder that pnpm
takes from the selector:

| Selector | Folder checked |
| --- | --- |
| `./apps/web`, `./apps/*` | as written, with wildcards |
| `./apps/web...`, `./apps/web^...`, `..../apps/web`, `...^./apps/web` | without the markers |
| `{./apps/web}`, `{apps/web}`, `@acme/*{./apps/web}`, `{./apps/web}[origin/main]` | the part in braces |
| `./apps/web[origin/main]` | as written. pnpm reads `[ref]` only after a name or after braces, so this names a folder with brackets. Write `{./apps/web}[origin/main]`. |
| `web`, `@acme/web...`, `[origin/main]`, `!./apps/web`, `.`, `./`, `../other` | none |

These are not pnpm selectors of a required folder, so nothing is reported:

- A flag that pnpm passes on: after `--`, after a script name (`pnpm build --filter
  ./x`, `pnpm run build --filter ./x`, `pnpm test --filter ./x`), or after
  `pnpm exec <program>` and `pnpm dlx`.
- A selector guarded by `-f`, `-d`, or `test`, which is optional.
- An unquoted shell brace expansion such as `pnpm --filter=@acme/{web,api} build`
  or `{1..3}` (quoted `"{a,b}"` stays a folder selector).

A command can start in another folder, through `cd`, `pushd`, `-C`, `--dir`, or a
`working-directory` of the step, the job defaults or the workflow defaults. Its
selector is accepted when the folder exists below that folder or below the
repository root, because pnpm 11 and pnpm 12 differ in which one they use.
Otherwise it is an [unanalyzable input](#unanalyzable-inputs).

For Vitest, Jest, Bun and Playwright, the `no-mistakes` preset requires
literal `configs` paths. Entries containing `*`, `?` or `[` are runner globs.
A complete check warns on an empty match and fails on malformed syntax.

The `no-mistakes` preset validates repository paths that the no-mistakes schema
defines as required. It includes project roots, test runner configs, Playwright
roots, TestPlan project and named-trigger paths, plus these
rule-specific option fields:

| Rule | Path fields |
| --- | --- |
| `agents-md-max-size`, `required-local-docs`, `require-test-per-subdir`, `rust-max-lines-per-file`, `rust-no-inline-allows`, `rust-no-inline-tests` | `roots` |
| `csharp-max-lines-per-file` | `roots`, `testRoots` |
| `doc-consistency` | `requiredFiles`, `requiredSubstrings[].file`, `bannedPatterns[].files` |
| `file-extension-policy` | `allowlist`, `scopes[].path` |
| `forbidden-dependencies` | `roots`, `excludeRoots`, `forbiddenFiles`, `exceptions[].roots`, `exceptions[].allowedFiles` |
| `forbidden-workspace-closure` | `lockfile` |
| `markdown-reachability` | `baselineFile`, `excludeRoots` |
| `markdown-structure-budget` | `baselineFile` |
| `nextjs-redirect-destinations` | `configPath`, `appRoot` |
| `package-json-registry-only` | `lockfile`, `scopes` |
| `package-json-workspace-coverage` | `packageRoots`, `allowlist` |
| `package-json-nested-workspace-coverage` | `roots` |
| `pnpm-release-age-policy` | `workspaceYaml`, `bunfigPath`, `dependabotPath`, `lockfilePath` |
| `bash-empty-array-nounset` | `files` |
| `zsh-readonly-parameter` | `files` |
| `shellcheck-runner` | `shellFiles`, `shebangDirs`, `skillsLockfile` |
| `strict-package-layout` | `packages[].root` |
| `tsconfig-alias-folder-mapping` | `tsconfig`, `baseDir` |
| `tsconfig-file-coverage` | `allow[].path`, `auxiliaryConfigs[].path` |
| `container-image-policy` | `dockerfileGlobs` |

Rule option names are not treated as paths globally. For example,
`workspace-package-cycles.allowlist` contains package-cycle identities and is
not path-validated. Likewise, `tests.playwright.navigationHelpers` contains
callee names such as `navigateTo` or `navigation.navigateTo`, not helper-module
paths. These names are not filesystem references. Negative selectors and empty
values are ignored.

## Counterexample

`config/app.yml` contains `paths.requiredFiles: ["missing.json"]`, and
`config/missing.json` does not exist.

```yaml
# config/app.yml
paths:
  requiredFiles:
    - missing.json
```

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` is accepted: `check` emits an analysis warning (requested effort low; effective effort max because this rule has no low implementation) and runs the rule at `max`.

### Unanalyzable inputs

The `pnpm-workspace-filters` preset cannot judge three kinds of selector:

- a folder that is only known when the command runs, such as `./$APP` or
  `./apps/${{ matrix.app }}`. Write the folders out to have them checked. A
  selector without a written folder, such as `$PACKAGE`, counts as a package name
  and is not reported;
- a folder that is missing below the repository root, in a command that starts in
  another folder. Run the command from the root to have it checked;
- a missing folder in a written-out selector after a dynamic word before
  `--filter`, such as `pnpm $FLAGS --filter ./apps/gone build` or
  `pnpm $(cat .pnpm-flags) --filter ./apps/gone build`, because that word may
  name a script. Write the dynamic word out or move `--filter` ahead of it.
  Existing folders (from the root or the starting folder) stay quiet.

`options.unanalyzable` decides what happens: `advise` (default) gives an advisory
that does not change the exit code, `report` gives a finding, and `ignore` omits
it. Missing folders that can be judged are findings under every value. The same policy
applies when a selected file cannot be read, for all presets and `keys`.

## Suppression

JSON cannot carry directives, so narrow `files`, `keys`, or `presets` with
rule configuration for exceptional JSON. YAML findings with a source line may
use a normal `no-mistakes` directive.

## Fix

Add the missing literal path, or a tracked file that matches the required glob, or remove the stale path from the configured field.

## Related rules

`no-mistakes-config` validates the active project
configuration; `structured-config-policy`
enforces required config shape and values.

## Invalid UTF-8

Config files and preset documents are decoded lossily, so a missing path next to a stray byte is still reported. Other read failures follow `options.unanalyzable` (default `advise`).
