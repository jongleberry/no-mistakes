# `no-mistakes symbols`

A wildcard re-export such as `export * from "./ink"` identifies its source
without enumerating individual names. The list marks that gap with
`reExport.namesNotListed`. Named re-exports and `export * as palette`
already give the exported name and omit the marker.

Signature impact for a JavaScript or TypeScript export includes calls in
Svelte and Vue scripts, even when no other module imports the component.
Template expressions alone do not establish a script call.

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

Renaming an export can break a named import even if its only use is a
documentation link. TypeScript and JavaScript signature impact lists these
files separately in `affectedImports` when present. It follows resolved
aliases and re-exports and excludes files already listed as exports or
callers. A barrel can keep its public name, so an importer on this list
may still compile. Consumers of a different type that embeds the changed
type can also break without importing it.

When a TypeScript function shares its name with a type import, signature
impact keeps all callers of that function and their suggested tests. A caller
can break when the type changes a parameter or an inferred return type, even
if the caller never names the type. This conservative result can include
calls that only depend on the value.

A computed namespace read can leave the selected member unknown. The reader
remains in the callers and also appears in `unanalyzed` when the analysis
cannot distinguish the imported type from the function.

A TypeScript caller can import a shared function through an alias defined
only in its own nested project. Signature impact uses the same covering
configuration as dependency traversal, so the report includes that caller
even when the repository root has no matching alias.

The signature impact of a Rust item warns about code that compiles a file whose
path cannot be read, when that file could hold another caller.

## Native member references

A C# call such as `clay.Stamp<int>(3)`, `this._field.Run()`, or
`_field?.Flush()` refers to the member through a field in another part of the
same partial type (same namespace, nesting, and compilation). When that field
is unconditional, unambiguously resolves to one type in scope, and is not
shadowed by a local or parameter, the caller is reported as definite.
Conditional or ambiguous fields, factory results, and alternative initializer
branches stay marked as possible because a local binding or another overload
can change the result. For a linked source file, each project that compiles it
can supply callers, fields and factory declarations. A local initialized by a
factory can also get its type from the factory's return declaration.
Parentheses and a null-forgiving operator preserve the initializer's type.
A cast or `as` supplies its own target type. When the arms of a conditional
or `??` yield different receiver types, either can be a possible caller
binding. Awaiting a known task uses its result type, including when a
local holds the task or the call uses `ConfigureAwait(false)`. Constructing an object
inside an arbitrary factory argument does not establish the return type.

In Swift, an extension can read a property of the extended type without
writing `self.`. This includes properties declared in another extension of
a nested type such as `Shell.Core` or a module-qualified type such as
`Forge.Bellows`. When the read is not shadowed by locals, parameters, or labels,
matches the property's static/instance kind, satisfies module import and
visibility boundaries, and has one owner in the target, signature impact
reports the caller as definite. Out-of-scope, shadowed, and private-member near
misses are excluded. When the owner is ambiguous within the target or several
files declare the same Swift function or property name, the caller stays
visible with a warning about that uncertainty.

## C# extension callers

C# extension methods can be called without naming their declaring class.
For example, changing `Twice(this int n)` can affect `n.Twice()`. Signature
impact marks such caller files as possible when the namespace is visible
and an overload accepts the argument count. It does not infer receiver
compatibility. An enclosing namespace is visible in a child namespace,
even without a using directive. For `this.value.Twice()`, the receiver is
`value`, so a method on the enclosing class does not hide the call. An
accessible instance method takes precedence when the receiver and argument
match are clear. For example, an instance method `Read(string)` cannot hide
a possible call to `Read(this Widget, int)` through `widget.Read(1)`.
Unknown argument types keep the call possible. A direct reference in the
same file wins over a possible match.

A method on an imported type with the same name cannot hide an extension
call on a type in the current or an enclosing namespace. Lookup checks
nested types in each enclosing class before namespace types. A conditional
`global using` in another file can leave the receiver uncertain, so the call
stays possible. Calls guarded by a build symbol such as `#if DEBUG` can
also appear as possible callers even if some builds omit them.

A test that makes a possible call or uses a possible production caller can
appear in `suggestedTests`. The `possible` flag belongs to callers only.
A suggestion identifies a test worth running and makes no claim that the
compiler bound the call to the extension.

In the [saved example](../../fixtures/symbols/extension-visibility),
the query for `Measure.Read` previously returned `"suggestedTests":[]`.
After accounting for the enclosing namespace and the wrapper's field,
the same query suggests the direct test at depth one and the test that
uses the wrapper at depth two.

```json
{
  "suggestedTests": [
    {"file":"Tests/ReadingTests.cs","depth":1,"via":["dotnet-ref"]},
    {"file":"Tests/WrapperTests.cs","depth":2,"via":["dotnet-ref"]}
  ]
}
```

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/symbols.md)
