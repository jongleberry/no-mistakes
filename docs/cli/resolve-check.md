# `no-mistakes resolve-check`

Unresolved imports can make downstream impact reports incomplete. The result
identifies imports whose targets could not be resolved.

It follows TypeScript, so that a reported import is one to fix. A path alias that
matches every name does not make packages and builtins missing, and an import that
TypeScript removes from the output needs no runtime file.

A generated file that Git ignores is not a missing import, so it does not fail the
check. It is reported apart, with the ignore rule, because a broad rule can also
hide a real mistake.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/resolve-check.md)
