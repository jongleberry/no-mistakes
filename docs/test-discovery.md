# Test Discovery

Test discovery has one ownership rule: configured project include/exclude globs
own discovery before any generic runner fallback runs.

## Invariants

- Configured `include` and `exclude` globs are evaluated first for each runner
  project.
- A file included by a configured project is project-scoped even when that same
  project excludes it.
- Excluded configured files must not be revived later by generic fallback.
- Runner fallback is a last resort. It may select only test-shaped files such as
  `*.test.*`, `*.spec.*`, or files under `__tests__/`.
- Fallback does not infer project-specific conventions. It uses explicit runner
  heuristics only after configured projects and cross-runner reservations are
  applied.
- Playwright top-level config `name` is policy metadata only. It is not a
  Playwright CLI `--project` value.
- When an explicit `tests.playwright.projects.<name>` policy emits a
  `--project <name>` target, absence is checked against the target's own
  loaded Playwright runner config — or against every loaded Playwright runner
  config when the target names none. When every checked config is statically
  read with a complete project list (including a fully read config with no
  `projects` key or `projects: []`) and does not declare `<name>` in
  `projects[].name`, the plan emits one advisory `playwright-project-missing`
  warning per missing project and keeps the command unchanged. The warning
  names the project, the config file(s), and the fix (declare the project in
  the runner config, or remove or rename the mapping). Partial or dynamic
  project lists (spreads, function calls, environment conditions, opaque names,
  or configs that were not fully read) in a checked config cannot prove absence
  and emit no warning. Top-level config `name` does not satisfy CLI
  `--project <name>`. The warning does not trigger full-suite fallback, does
  not count as incomplete evidence, and does not change the exit code.
- `TestExecutionTarget` describes executable command metadata: runner, config,
  whether a Vitest source uses `--workspace`,
  optional executable project argument, base command, and runner arguments.

## Internal Project Metadata

`ConfigProject.policy_name` is the stable name used for matching configured
policies. `ConfigProject.runner_project_arg` is the executable project name that
may become `--project <name>` in a runner command.

Vitest project names populate both fields. Playwright `projects[].name`
populates both fields. Playwright top-level config `name` populates only
`policy_name`, because Playwright does not accept it as a CLI project selector.
Vitest and Playwright explicit policies set both fields to the policy name. A
Swift `tests.swift.projects` policy sets `policy_name` to the key and leaves
`runner_project_arg` empty. Discovered Swift test targets set both fields to
the target name.


## Swift

Swift discovery is explicit and package-scoped. Configure SwiftPM package roots
with `tests.swift.packages`; each `Package.swift` contributes discovered
`.testTarget(...)` targets under `Tests/<target>/**/*.swift`. Targets run as
`swift test --package-path <package> --filter <test-target>`.
`tests.swift.baseCommands` replaces only the `swift test` base command; the
target still appends `--package-path` and `--filter`.
