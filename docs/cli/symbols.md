# `no-mistakes symbols`

When Rust declarations share a name, signature impact reports the ambiguity
and groups references by declaration. The summary covers all matching items.
For example, a change to `Printer::emit` can break an implementation even
when the implementing file never calls the free function `emit`.

Named imports and exports reveal which declarations connect modules.
Symbol-level results narrow the scope of a change within a file.

The signature impact of a Rust item warns about code that compiles a file whose
path cannot be read, when that file could hold another caller.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/symbols.md)
