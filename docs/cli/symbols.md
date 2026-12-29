# `no-mistakes symbols`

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

C# extension methods can be called without naming their declaring class.
For example, changing `Twice(this int n)` can affect `n.Twice()`. Signature
impact marks such caller files as possible when the namespace is visible
and an overload accepts the argument count. It does not infer receiver
compatibility. A known instance method with a matching name and argument
count takes precedence. A direct reference in the same file takes precedence
over a possible match.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/symbols.md)
