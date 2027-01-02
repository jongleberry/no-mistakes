# `forbidden-calls`

Prevents configured roots from invoking selected JavaScript, TypeScript, Rust, C# or Swift functions.

Rust applications follow proven declarations across workspace packages. If
`use crate::ledger::send as dispatch` imports a protected function, calling
`dispatch()` reaches it. Calling `preview::send()` reaches a different
declaration and stays clean. Calls to external crates and standard library
constructors such as `Some(x)` and `Vec::new()` also stay clean. A local
declaration that shadows one of those names still gets checked.
A missing target declaration makes the check incomplete, so a renamed or
deleted function cannot silently disable the policy.
A method on an unknown receiver goes through
the unanalyzable policy. Transitive checks follow resolved helpers and
stop at calls whose binding cannot be proven.

C# applications follow declarations in configured .NET projects and their
project references. A ban on `Ledger.Stamp.Mark(int)` catches
`Stamp.Mark(1)` but leaves `Stamp.Mark("copy")` and `Desk.Entry.Mark(1)`
alone. A transitive check also catches a call inside `Stamp.Forward()`.
When an interface or dynamic receiver has no proven implementation, the
rule sends the unknown call and its reason through `unanalyzable`.
Missing declarations make the check incomplete.

Swift applications follow declarations in configured Swift packages. A ban on
`Mailer.send(to:)` catches `mailer.send(to: "desk")`. A transitive check also
follows `mailer.forward {}` to the forbidden call in the extension that
defines `forward`. The overload
`mailer.send(id: 1)` and the unrelated `queue.send(to: "pending")` stay
clean. When a protocol, overridable method or closure has no single proven
target, the rule reports the reason through `unanalyzable`.

## Component scripts and MDX

Vue and Svelte scripts, Astro front matter and scripts, and MDX expressions
use the same call targets and argument predicates as TypeScript. For example,
if the first argument must equal `restricted`, `{execute('restricted')}`
matches on its MDX line and `{execute('safe')}` does not. Fenced examples
and component tags do not count as calls.

A component can load a local script even when the component is outside the
report filter. For example, a TypeScript-only policy follows an import of
`View.vue` to `view.ts`. The script's path decides whether to report its
calls or a missing or broken source. Script gaps go through `unanalyzable`
on the component when both paths match, or on the script when only it matches.
Inline script errors and unsupported languages use the component path.
A root-relative URL counts only when it names a visible JavaScript
or TypeScript source in the project.

Inline and external scripts use the same root selection. A file root includes
every function. A module root starts at initialization, while function and
callback roots start only at the selected callable. Transitive imports run
the component's initialization and follow its calls within the depth limit.
An unused function in an imported component stays out of the result.

Browser scripts add no dependencies or diagnostics. These include URLs with
a scheme or leading `//`, scripts in `svelte:head`, and Astro scripts with
a computed `src` or any attribute besides `src`.

## Why and when

Use this rule for a call boundary that cannot be expressed as an import
boundary: tests that must not schedule real timers, for example, or a server
layer that must not call a client-only helper. It uses the prepared,
binding-aware call graph rather than text matching, so an imported alias and a
static namespace member resolve to their canonical target while a shadowed
global is not mistaken for the global API.

A callback root isolates work triggered by a timer. For example,
`setTimeout(() => fetch("/updates"), 100)` starts a request when time passes.
A debounce such as `setTimeout(() => { pending = false; }, 100)` only updates
state. A request elsewhere in the scheduling function falls outside this root.
Transitive traversal also catches requests in imported helpers and a timer
that schedules itself again.

Static destructuring of the global `Bun` object preserves the identity of every
member. For example, `const { write: save } = Bun` makes `save(...)` a call to
`Bun.write`. A parameter named `Bun` shadows the global. Its alias can still produce an `unknown call` finding.

A global is the same function through the global object, so forbidding
`setTimeout` also forbids `window.setTimeout()` and `globalThis.setTimeout()`.
A test helper with its own `window` parameter is left alone.

## What it catches

It reports selected call or constructor occurrences reachable from configured
roots. `exact` selectors match the source callee spelling even when the call
cannot be resolved canonically, so `exact: page.waitForTimeout` still reports
`page.waitForTimeout()`. `terminal` selectors match the last member of a
resolved target and, for unresolved member calls, the last segment of that
source spelling. Identifier receivers (`page.waitForTimeout()`), renamed
receivers (`browser.waitForTimeout()`), `this.waitForTimeout()`, static
computed members (`page["waitForTimeout"]()`), and chained receivers recorded
as `<unknown>.waitForTimeout()` all match `terminal: waitForTimeout`. Dynamic
computed access such as `page[method]()` and other unresolved, shadowed, or
dynamic calls report `unknown call` by default. Such a report says that the rule
cannot judge the call, so the `unanalyzable` policy decides whether it fails.
Instance calls through `this`
on exported classes (or classes with exported descendants) also report
`unknown call` when the target member is `public` or `protected`, because a
subclass outside the file can override it. Visibility belongs to the called
member, not the caller: a TypeScript `private` method stays statically resolved
unless a JavaScript subclass in the repository overrides it or exports an open
JavaScript descendant, whereas a `private` method that calls a `protected` or
`public` member through `this` still dispatches through an overridable
receiver. Set `unknownCalls: ignore` to omit unmatched unknown calls; definite
selector matches, including resolved cross-file subclass overrides under
`traversal: transitive`, still report.

## Vitest mock factories

A transitive check can skip a forbidden export when every path from a
downstream call to the export crosses a fully mocked module. For example,
this test replaces the analyzer that its helper calls:

```ts
const { analyzeProject } = vi.hoisted(() => ({ analyzeProject: vi.fn() }))
vi.mock(import('external-analyzer'), () => ({ analyzeProject }))
```

The rule recognizes the binding destructured from the top-level hoisted
object. Returning `{ analyzeProject: mocks.analyzeProject }` instead keeps the
downstream call in the report, as does passing options to `import()`.
A factory can create `vi.fn(() => ({}))` inline, but the same callback inside
the hoisted object prevents the rule from proving full replacement.
Calls in the file that declares the mock remain in scope.

## Valid example

A selected file with statically resolved calls and no forbidden timer API
passes. This test clock advances without scheduling a real timer.

```ts
let now = 0;
function advanceClock(ms: number) {
  now += ms;
}
advanceClock(1);
```

The consumer acceptance matrix in
`test-cases/rules/forbidden-calls/consumer-matrix/` is the packaged-CLI
contract for repeatable timer, mock-migration, glob, and discovery behavior.
Release validation runs that fixture through `no-mistakes check --format json`.
Each material source case is asserted by application identity, target, import
spelling, and line; YAML application indexes must match declaration order.
`test-cases/rules/forbidden-calls/workspace-package/` covers `function` targets
reached through a workspace package name and one of its `exports` subpaths.

## Counterexample

```ts
// src/timers.ts
setTimeout(() => {}, 0);
```

## Related rules

[`forbidden-dependencies`](forbidden-dependencies.md) protects module
reachability; `forbidden-calls` protects the binding-aware invocation boundary
inside those modules.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/forbidden-calls.md).

## Arrays with a spread

An `arrayIncludes` condition can now report `call(["banned", ...rest])` even
when the rule ignores unknown arguments. The fixed prefix proves the array
contains `"banned"`. For `call(["allowed", ...rest])`, the spread leaves
membership unknown, so the prefix alone cannot prove exclusion.

A module export target can protect a source directory and its submodules.
For example, a timer callback calling a helper defined under `src/api/client`
is flagged through an alias, a namespace import or a barrel. A sibling import
of `./topics` in `src/local` that resolves to a local helper stays clean.

Exact import spellings such as `./topics` still match. Repository paths
require a trailing `/**` for a directory or a file extension for a single
file. This keeps the `events` package separate from the `events/**` source
tree. When a factory creates an exported value, the resolved module still
identifies its source even without a known function declaration.
