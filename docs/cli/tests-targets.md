# `no-mistakes tests targets`

Vitest commands run in a subshell when a config declares a working directory.
The JSON target records that root-relative directory in `cwd`. Its config and
test arguments are relative to that directory. Test identities stay relative
to the repository so they still match changed files.

The result maps known test files to their runner and project commands, removing
ambiguity when several projects share a test framework.

Kotlin Multiplatform tests use the JVM task declared in the package's
`build.gradle.kts`. A default JVM target runs `jvmTest` and a target named
`desktop` runs `desktopTest`. A shared test needs a single identifiable JVM
target. If the task is uncertain, the report retains `test` and warns with
`kotlin-task-unresolved`. Conventional `src/test` keeps its existing command.

Playwright resolves `testDir` relative to its config. A nested config owns
the same specs whether it spells that directory `./e2e` or `e2e`.

A Python helper such as `tests/runner.py` can define or import `runTest`
without collecting any tests. This name identifies a possible
`unittest.TestCase` method. A file containing only a plain, zero-argument
`runTest` function or a direct import of that function has no pytest command.
Command output exits 2 for this helper. Discovery keeps the command when
other statements could attach the function to a case or build a subclass.

For .NET, any configured project or imported MSBuild file that failed to load
is reported in `warnings` with its path and reason. When every requested file
belongs to a project that loaded, the command succeeds. When a requested file
has no owner and a configured project failed to load, that failed project could
own the file, so lookup exits with an error naming the unowned files and failed
projects instead of reporting the file as unowned. A generic `dotnet test` chosen
from the file name alone does not count as an owner there.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/tests-targets.md)
