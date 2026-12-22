# `no-mistakes tests targets`

The result maps known test files to their runner and project commands, removing
ambiguity when several projects share a test framework.

For .NET, any configured project or imported MSBuild file that failed to load
is reported in `warnings` with its path and reason. When every requested file
belongs to a project that loaded, the command succeeds. When a requested file
has no owner and a configured project failed to load, that failed project could
own the file, so lookup exits with an error naming the unowned files and failed
projects instead of reporting the file as unowned.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/tests-targets.md)
