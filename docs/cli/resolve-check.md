# `no-mistakes resolve-check`

Unresolved imports can make downstream impact reports incomplete. The result
identifies imports whose targets could not be resolved.

It follows TypeScript, so that a reported import is one to fix. A path alias that
matches every name does not make packages and builtins missing, and an import that
is only used for its types needs no runtime file.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/resolve-check.md)
