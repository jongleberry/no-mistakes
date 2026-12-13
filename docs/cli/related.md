# `no-mistakes related`

> Deprecated.

This compatibility alias accepts the same options and produces the same reports
and exit codes as `dependents`. Executing it writes one deprecation warning to
stderr; stdout is unchanged, including `--format json`.

The async Node API `related(options)` remains available with an `@deprecated`
tag. Node calls do not print the CLI warning.
See the [migration guide](../migrations/deprecated-surfaces.md).
