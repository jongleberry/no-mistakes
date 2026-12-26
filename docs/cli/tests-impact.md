# `no-mistakes tests impact`

The impact report connects changed files or symbols to affected tests. It helps
explain the reach of an edit before a run.

When a Playwright setup spec changes, `tests plan` without a framework and
`tests impact` keep possible consumers at low confidence if the prerequisite
name or dependency list cannot be read statically. The report warns with
`playwright-project-dependency-unresolved`. Projects without dependencies
stay out of this expansion.

In a Cargo workspace, changing a module can break its own unit tests and
the integration tests, examples and benchmarks that use it. Impact follows
the same Rust module and static fixture links as Cargo planning. It names
the reason when a manifest change or uncertain dependency requires a wider run.

When MSBuild cannot evaluate a .NET project, or when a configured .NET project
is missing, unreadable or invalid, the report warns with the project path and
reason while preserving selections from readable projects. Without the .NET SDK,
a malformed imported MSBuild file such as `Directory.Build.props` is reported
once under its own path with the configured projects it affects. The warning
leaves test selection and fallback policy unchanged.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/tests-impact.md)
