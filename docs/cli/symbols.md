# `no-mistakes symbols`

When a TypeScript or JavaScript file cannot be parsed, a list request still
shows symbols from the other files. The command exits nonzero because the
answer is incomplete. A request with no usable file still fails without a list.

When Rust declarations share a name, signature impact reports the ambiguity
and groups references by declaration. The summary covers all matching items.
For example, a change to `Printer::emit` can break an implementation even
when the implementing file never calls the free function `emit`.

Each Rust candidate lists a file and line once. If a line contains both a
confirmed reference and a possible one to the same item, the confirmed
reference wins. The line can still be uncertain for another candidate.

Named imports and exports reveal which declarations connect modules.
Symbol-level results narrow the scope of a change within a file.

The signature impact of a Rust item warns about code that compiles a file whose
path cannot be read, when that file could hold another caller.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/symbols.md)
