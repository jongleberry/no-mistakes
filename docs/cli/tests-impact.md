# `no-mistakes tests impact`

The impact report connects changed files or symbols to affected tests. It helps
explain the reach of an edit before a run.

When MSBuild cannot evaluate a .NET project, or when a configured .NET project
is missing, unreadable or invalid, the report warns with the project path and
reason while preserving selections from readable projects. The warning leaves
test selection and fallback policy unchanged.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/tests-impact.md)
