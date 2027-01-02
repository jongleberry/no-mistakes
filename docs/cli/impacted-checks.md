# `no-mistakes impacted-checks`

A TypeScript call supplied by a configured auto-import declaration selects
the same Vitest checks as an explicit import. A missing or invalid sibling
declaration adds a warning while valid declarations still contribute edges.

Jest and Vitest checks include tests affected by either the TypeScript
`moduleSuffixes` target or the plain file a runner can load. A plain file
can trigger a test even when it has no compiler-facing dependents.

An SQL view can change what tests see without an import. When no runner
accounts for a changed SQL definition, the [test plan warning](tests-plan.md)
names the file and the trigger setting. It does not add checks.

Long lists of files in planner warnings show the first five sorted paths,
the remaining count and the total. The full list is available with
`--full-warning-files` without changing the selection policy.

An unfinished TypeScript or JavaScript edit can hide a path to a test.
A `source-parse-error` warning names the file even when the selection is empty.
Recovered imports still select tests. The warning alone never selects a full suite.

A changed file can require several kinds of validation. The report collects
applicable checks and explains when a broader fallback was necessary.

For Storybook’s Vitest addon, browser checks use the project’s story patterns.
A unit test for the same component stays with its unit project.

Vitest checks keep the working directory of each mapped config. Two packages
with the same local test path and command run separately. Identical commands
at the repository root appear once whether `cwd` is `.` or omitted. The report keeps
`files` relative to the repository so each command can be traced to its tests.

Generic checks with `entrypoints` follow code and resource dependencies.
They skip `vitest-setup`, `playwright-project-dependency`, and workflow edges.
Editing a Playwright prerequisite can therefore select a dependent test
without triggering a generic check for that test’s entrypoint.

When MSBuild cannot evaluate a .NET project, or when a configured .NET project
or imported MSBuild file fails to load, the report records the failure in
`warnings` while keeping checks from readable projects.

A source or manifest that cannot be read is named in `warnings` too, because a
test connected through it can be missing from the checks.

In a partial Git clone, `--base` still lets Git fetch missing objects and
prints one short note on stderr that Git may download missing objects. The
note is omitted from JSON `warnings` and from full clones.

A changed Cargo file that belongs only to a benchmark target (`[[bench]]` or
Cargo-discovered `benches/` without `test = true`) emits `cargo-bench-skipped`
without forcing the Cargo test suite, even when the benchmark contains
macros or file reads that cannot be judged. Configured `checks.commands` (such as a
command that runs `--all-targets`) still run. A test, library, binary, example or build script
that reads or compiles the file keeps it in scope, even if the file was
deleted. Benchmarks with `test = true` and workspaces with an unreadable
manifest keep their existing behavior. A test, test helper, library or binary
that cannot be parsed might read the benchmark, so it also keeps benchmark
files in scope.

When what changed matches a topic a bundled rules skill covers, such as a
workflow, a lockfile, or selected tests, the report names that skill, so an
agent that did not load it can read the guidance before it edits. A topic with
no signal in the run names none.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/impacted-checks.md)
