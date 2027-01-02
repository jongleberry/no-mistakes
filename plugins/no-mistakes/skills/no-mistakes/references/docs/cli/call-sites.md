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

List calls to an exported function or class with coarse argument shapes.

```sh
no-mistakes call-sites src/api.mts handler --format json
```

Use this to see how a function or class is actually called before changing its signature.
The query prepares one project-wide call graph and reports invocations whose
resolved callable identity matches the export. Each call site reports `file`,
`line`, enclosing `caller` (when determinable), `argCount`, `hasSpread`, and a
per-argument `args` shape.

An exported class (or factory-created binding such as `export const Paint = makeClass()`)
can be queried; resolved `new` calls are listed. `super(...)`, `Reflect.construct`,
and `new (await import(...)).Name()` are not listed, so a short list does not rule
those out.

Check `possible` before counting proven callers. Given
`type Box = { tools: Pick<typeof import("./ink"), "dye"> }`, the call
`box.tools.dye(1)` on a parameter annotated `Box` can invoke a substitute.
Its row has `possible: true` and the observed argument shapes. This also
applies to `new palette.Paint()` when `Paint` is a factory result. The query
follows export aliases, re-exports, local type aliases and explicitly typed
properties. Nested `Pick` and `Omit` types narrow the possible members using
literal keys or unions of literal keys.

Use TypeScript line numbers for calls and constructions. Literal U+2028
and U+2029 each advance `line` by one, even inside a string. A Git diff
counts only LF and can show the same call on an earlier line.

Argument shapes are coarse syntactic tags — `string`, `number`, `boolean`,
`null`, `identifier`, `object`, `array`, `arrow`, `call`, `spread`, or `other` —
with no type inference. Named, star, and import-then-export barrels are followed.
Named/default imports, namespace calls (`ns.handler()`), static computed members
(`ns["handler"]()`), and statically resolvable lexical aliases
(`const h = handler; h()`) use the canonical call resolver. Renamed exports use
their local callable identity. A nested binding that shadows an import is
excluded, as are type-only imports.

Query a barrel directly with `no-mistakes call-sites index.ts button --format json`
when `export *` resolves `button` to a unique function or a value initialized
by a call. For `const button = makeStyle()`, the barrel and declaring file
report the same direct calls. Conflicting stars, missing names and type-only
exports fail validation.

Check the initializer before treating an empty list as evidence of no callers.
For `makeKit().button` and `await makeStyle()`, both queries return an empty
list. For `makeStyle() ?? fallback`, the declaring file returns an empty list
and the wildcard barrel fails validation.

For a variable initialized with an arrow or function expression, query the
variable name even when parentheses, `as`, or `satisfies` wrap the function.

Dynamic callee selection and aliases invalidated by reassignment may remain
unresolved. Files with parser failures contribute no call sites. Use `rg` on
the returned files when exact call text matters.

Key options: `--root`, `--tsconfig`, `--format`, and `--json`.
Omitted `--format` is human when stdout is a terminal and JSON otherwise.

Node API: `callSites(options)`.

The reverse scan adds `partial` and `incompleteFiles` to structured output.
Each incomplete file reports a root-relative `file`, a `reason`
(`operational-error`, `parse-error`, `component-resource-gap`, `missing-facts`, `missing-symbols`,
`computed-created-require`, `computed-import`, `unresolved-glob`,
`jsdoc-import`, `incomplete-cjs-exports`, or `unread-include`), and a `message`. The
list covers the prepared
TS/JS candidate inventory: a failed file
may contain an import that cannot be recovered, so its relevance can be unknown.
Recovered imports may still contribute results when a parser diagnostic exists.
`partial: false` means no recorded collection gaps; it does not guarantee that
all runtime references or unsupported syntax were resolved. When `partial` is
true, treat empty lists and zero counts as known results, not proof of absence.
Human output prints the same warnings. `--format paths` retains the path list
without diagnostics; use JSON before making decisions that depend on absence.

## Language files

For a configured Swift, .NET, Python, Go, Rust, Rails, PHP, Java, Kotlin,
Elixir, or Dart declaration, `call-sites` lists proven references of that name.
PHP rows include `use` sites, same-namespace class references and fully
qualified class references. The query does not guess a dynamic call, a lowercase
Python or Rust function call, or any name the extractor did not record. Each
row has `referenceOnly: true`. `argCount`, `hasSpread`, and `args` stay present
and empty, and they are not a proven zero-argument call. `caller` is omitted.
The query emits one row per referencing file and sorts by file and line. It
looks for the qualified name before falling back to the last segment. If the
name only appears inside a string, it uses that line. If the frontend proves
the reference but no matching text is available, the row points to line 1.
For Rust, query the file that defines the inherent method. Calls through
aliases follow each concrete owner across configurations. A single named
type argument on an alias or implementation can distinguish specializations.
With blanket implementations or complex arguments, inspect all matching files.
A name that is not a declaration errors. For Rust, `partial` is true with the
reason `unread-include` when a package compiles a file that cannot be told and
that file could hold another reference, also when `callSites` is not empty. Open
the file that `incompleteFiles` names. Otherwise `partial` stays false
when the configured files were scanned; the missing call shape is a documented
limit, not a collection gap. There is no `--config` flag; the command reads
the `.no-mistakes.yml` at `--root`.

For Rust, use `call-sites src/parser.rs Parser::parse` to restrict the result
to one owner. A bare name can return `ambiguous: true`. Inspect each
`candidates[].references` list for locations and uncertainty, including
trait implementations. See [Rust members](../../symbols.md#rust-members).

For a Python method, use the qualified form `call-sites cart.py Cart.total`.
Receiver calls count only when both the receiver class and the method owner are
statically proven; an inherited method with a computed or unresolved base is
unproven. A same-named call with an unproven receiver or owner is not a row; it
makes the result partial with reason `unproven-python-receiver` and the call's
file and line. These rows and diagnostics cover calls outside the queried file;
calls in the queried file itself remain excluded.

Use the same qualified form for a method defined under `if` or `try`. Check
`incompleteFiles` for calls whose dispatch depends on the branch. For a missing
method, inspect `__getattr__` and `__getattribute__` on the class and its bases.
