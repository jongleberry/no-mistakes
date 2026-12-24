# `no-mistakes react usages`

A component API change can affect render sites, stories and tests. The report
shows JSX uses, supplied props, related imports and exported prop types. It
follows imports as the dependency graph does, so a caller behind a path alias, a
workspace package or a barrel file is not left out. When the target file itself
cannot be read or parsed, the report says that its prop types are unknown instead
of showing an empty list.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/react-usages.md)
