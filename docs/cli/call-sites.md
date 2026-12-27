# `no-mistakes call-sites`

A signature change can break callers even when imports stay the same. Each
matching call identifies its location and, where known, the enclosing caller,
argument count, spreads and coarse argument shapes.

A TypeScript caller can reach an exported function through a nested project's
`paths` mapping even when the target lies outside its `baseUrl`. A root alias
that does not apply to the caller cannot establish a call site.

TypeScript assertions and `satisfies` preserve the identity of an exported
arrow or function expression. For example, calls to `export const paint =
((shade: string) => shade) as Paint` still appear under `paint`.

A barrel that uses `export *` can be queried directly when the graph resolves
the name to one value export. For example, if `styles.ts` exports the result
of `makeStyle()` as `button`, querying `button` on the barrel reports the same
direct calls as querying `styles.ts`. A non-callable result has no direct
calls. Conflicting stars, missing names and type-only exports are rejected.

For `harvest().then(log)`, querying `harvest` reports one zero-argument call.
The callback belongs to `then`.

Rust associated calls through a type alias and the original type lead to
the same inherent implementation, including when the implementation itself
names an alias. This keeps callers visible across module boundaries.

A Rust package can compile a file whose path cannot be read. When that file could
hold another caller, the report is partial and names the code, so a short list is
not taken for a complete one.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/call-sites.md)
