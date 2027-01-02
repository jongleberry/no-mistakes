# `no-mistakes call-sites`

A Swift extension property read that is not shadowed and satisfies target,
import, visibility, and owner boundaries, and a C# call through an
unambiguously typed field declared in a sibling part of the same partial type
(including `this.field.M()` and `field?.M()` within the same namespace, nesting,
and compilation), count each caller file once as a proven reference. Shadowed
locals or parameters, unrelated types, inaccessible cross-module extensions,
private members in other files, and mismatched namespaces or projects do not
match. A C# receiver inferred from a factory or alternative values, conditional
or ambiguous partial fields, and Swift extension reads whose owner is ambiguous
within the target remain possible. Native call sites return one row per file.
A definite reference takes precedence over a possible match in that file. Only
a possible match on its own carries `possible: true`. If all uses are possible,
the dead-exports report marks the member with `uncertain: true`.

A Rust file can define both a free function and a method named `parse`.
An ambiguous result groups references by declaration. A call through a
receiver of unknown type can appear under several methods, marked uncertain.
A trait implementation also counts as a reference to its member.

Each Rust candidate lists a file and line once. If a line contains both a
confirmed reference and a possible one to the same item, the confirmed
reference wins. The line can still be uncertain for another candidate.

A signature change can break callers even when imports stay the same. Each
matching call identifies its location and, where known, the enclosing caller,
argument count, spreads and coarse argument shapes.

TypeScript and JavaScript constructor calls such as `new Paint("blue")`
show the arguments passed to the exported class or factory-created binding
(such as `export const Paint = makeClass()`). A local class or parameter named
`Paint` shadows the import, so constructing it does not count. `super(...)`,
`Reflect.construct`, and `new (await import(...)).Name()` are not listed.

In TypeScript, a parameter with `tools: Pick<typeof import("./ink"), "dye">`
can receive a different implementation. A call to `box.tools.dye(1)` is a
possible caller of the exported `dye`. Its argument shape is known even
when the runtime target is uncertain. The same applies to calls and
constructions through nested `Pick` and `Omit` types. If two exports come
from separate calls to the same factory, a caller of one counts only for
that binding and its export aliases and re-exports.

Call locations count literal U+2028 and U+2029 as line breaks, as TypeScript
does. After both characters the call appears two lines later than in an
LF-based diff. Escaped sequences do not move the call.

A TypeScript caller can reach an exported function through a nested project's
`paths` mapping even when the caller has no `baseUrl` or the target lies
outside it. This includes named and namespace imports through barrels. A root alias
that does not apply to the caller cannot establish a call site.

TypeScript assertions and `satisfies` preserve the identity of an exported
arrow or function expression. For example, calls to `export const paint =
((shade: string) => shade) as Paint` still appear under `paint`.

Through `export *`, `call-sites` can resolve a unique function or a value
initialized by a call. A direct factory result such as
`const button = makeStyle()` has the same direct calls through the barrel
and the declaring file. Conflicting stars, missing names and type-only
exports fail validation.

An empty list can also mean the analyzer lost track of a callable. For
`makeKit().button` and `await makeStyle()`, both files return an empty list.
For `makeStyle() ?? fallback`, the declaring file returns an empty list and
the wildcard barrel fails validation.

For `harvest().then(log)`, querying `harvest` reports one zero-argument call.
The callback belongs to `then`.

Rust associated calls through a type alias and the original type lead to
the same inherent implementation, including when the implementation itself
names an alias. When feature configurations reverse which of two names is
the alias, both names can still reach the shared implementation. Aliases of
`Container<u8>` and `Container<String>` lead to separate implementations
even when both provide a method called `open`.

A Rust package can compile a file whose path cannot be read. When that file could
hold another caller, the report is partial and names the code, so a short list is
not taken for a complete one.

A Python method can be queried as `cart.py Cart.total`. Calls through a receiver
count as references only when both the receiver's class and the method owner are
statically proven. An inherited method must have a proven base chain; a computed
or unresolved base leaves the owner unproven. A call to the same method
name whose receiver class or method owner cannot be proven is not a reference;
the answer is partial with `unproven-python-receiver`, naming that call's file
and line. If no code calls that method name, no such diagnostic appears.
Receiver rows and receiver-gap diagnostics cover calls outside the queried
file; calls in the queried file itself remain excluded from `call-sites`.

<!-- cspell:ignore getattr getattribute -->

A known subclass can change which method runs for `self` or an annotated
parameter, even when the method is inherited. Known ancestry still counts
when another base cannot be read. If an override or an unread mixin could
change dispatch, the call is unproven. A missing method is also unproven
when `__getattr__` or `__getattribute__` could supply it. Methods defined
under `if` or `try` can be queried, but their dispatch remains uncertain.

In `item: Base = Child()`, the constructor determines the receiver. A
constructor default on a parameter leaves the receiver unproven because
the caller can supply another value.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/call-sites.md)
