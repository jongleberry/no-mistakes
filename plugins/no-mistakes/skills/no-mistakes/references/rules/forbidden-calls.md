# `forbidden-calls`

Prevents configured roots from invoking selected JavaScript, TypeScript, Rust, C# or Swift functions.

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

With `traversal: transitive`, imports do not consume call hops. An imported
component's local script runs at the depth of its loader. For example,
when module initialization calls a function that imports a component,
a call at the top of the external script is the second hop. It is excluded
at `maxDepth: 1` and included at `maxDepth: 2`. Only reachable calls enter
the script's functions. A file root on the component includes the script's functions.
The rule checks required scripts for gaps independently of `maxDepth`.

Inline and external scripts use the same root selection. A file root includes
every function. A module root starts at initialization, while function and
callback roots start only at the selected callable. Transitive imports run
the component's initialization and follow its calls within the depth limit.
An unused function in an imported component stays out of the result.

Browser scripts add no dependencies or diagnostics. These include URLs with
a scheme or leading `//`, scripts in `svelte:head`, and Astro scripts with
a computed `src` or any attribute besides `src`.

## Swift declarations

List Swift package directories in `tests.swift.packages` and set `swift: true`
on a separate application. This example follows calls from `run` through
helpers to one overload of `send`.

```yaml
# .no-mistakes.yml
version: 2
tests:
  swift:
    packages: [Mail]
rules:
  - rule: forbidden-calls
    scope: repository
    options:
      swift: true
      roots:
        - function: { file: Mail/Sources/Desk/Entry.swift, symbol: run }
      traversal: transitive
      targets:
        - function: { file: Mail/Sources/Delivery/Mailer.swift, symbol: "Mailer.send(to:)" }
```

Use file, function, module or glob roots and `function` targets without
argument predicates. Choose `direct` (default) for calls in the selected
sources or `transitive` to follow helpers. Name the declaration file, including
for an extension. Use `Mailer.send` for a unique method in that file. For
overloads on the same type in one file, include all argument labels, such as
`Mailer.send(to:)` or `Mailer.send(id:)`. Append `#static` for an overloaded
type method. To check initializers, use `invocations: [construct]` and a
symbol such as `Mailer.init`. The type must declare that `init` in source.
You cannot target a synthesized initializer. The default is `[call]`.

For an incomplete check, verify the symbol, package paths and target
dependencies in `Package.swift`. Calls without a proven declaration follow
`unanalyzable`. Use `unanalyzable: advise` for advisories or
`unknownCalls: ignore` to omit unknown calls. Replace a forbidden call with
an allowed method. For an intentional exception, put
`// no-mistakes-disable-next-line forbidden-calls` above the reported call.

## C# declarations

Set `csharp: true` on a separate application. Configure the caller and target
projects under `tests.dotnet.projects` or use `tests.dotnet.solutions`.

```yaml
# .no-mistakes.yml
tests:
  dotnet:
    projects:
      desk: { project: Desk/Desk.csproj }
      ledger: { project: Ledger/Ledger.csproj }
rules:
  - rule: forbidden-calls
    scope: repository
    options:
      csharp: true
      roots: [{ function: { file: Desk/Entry.cs, symbol: Desk.Entry.Run } }]
      traversal: transitive
      targets:
        - function: { file: Ledger/Stamp.cs, symbol: Ledger.Stamp.Mark(int) }
```

Use file, function, module or glob roots. Choose `direct` for calls in
selected sources or `transitive` to follow helpers. Targets must be
repository functions without argument predicates. Include the namespace
and type in the symbol. Append parameter types for overloads. To select
a constructor, use `invocations: [construct]` and a symbol such as
`Ledger.Stamp..ctor`. The default is `[call]`.

Check project references and declaration names for incomplete results.
For ambiguous calls, choose `unanalyzable: advise` for advisories or
`unknownCalls: ignore` to omit them. Replace a forbidden call with an
allowed method or put `// no-mistakes-disable-next-line forbidden-calls`
above a permitted exception.

## Rust declarations

List caller and target packages under `tests.rust.packages`. Set `rust: true`
on each Rust application. Use a repository-relative declaration file and a
file-local symbol, including inline modules and the implementing type where
applicable, such as `ledger::Book::send`. Imported aliases use the original
declaration. If a Rust target cannot be resolved, check the file, the full
symbol scope and the target package in `tests.rust.packages`. The check
reports an incomplete result even with `unknownCalls: ignore`.
Keep JS and TS selectors in separate applications.

```yaml
# .no-mistakes.yml
tests:
  rust:
    packages: [crates/ledger, crates/preview]
rules:
  - rule: forbidden-calls
    scope: repository
    options:
      rust: true
      roots: [{ file: crates/preview/src/lib.rs }]
      traversal: transitive
      targets:
        - function: { file: crates/ledger/src/lib.rs, symbol: "Book::send" }
```

Choose file, function, module or glob roots. Use `direct` for calls in the
selected sources or `transitive` for reachable helpers. Rust accepts only
`function` targets and `call` invocations. Argument conditions, callback
roots and test runner roots are unsupported. Unproven receivers and ambiguous
calls follow `unanalyzable` unless `unknownCalls: ignore` omits them.
Use `// no-mistakes-disable-next-line forbidden-calls` above a permitted call.

## Why and when

Use this rule for a call boundary that cannot be expressed as an import
boundary: tests that must not schedule real timers, for example, or a server
layer that must not call a client-only helper. It uses the prepared,
binding-aware call graph rather than text matching, so an imported alias and a
static namespace member resolve to their canonical target while a shadowed
global is not mistaken for the global API.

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
dynamic calls report `unknown call` by default. Instance calls through `this`
on exported classes (or classes with exported descendants) also report
`unknown call` when the target member is `public` or `protected`, because a
subclass outside the file can override it. Set `unknownCalls: ignore` to
omit unmatched unknown calls; definite selector matches, including resolved
cross-file subclass overrides under `traversal: transitive`, still report.

## Options and roots

### Options and defaults

`forbidden-calls` is repeatable. Each application has its own `name`, file
selection, roots, targets, traversal, and message; applications run in YAML
order and may intentionally overlap.

`options.roots` accepts a `file` or `module` root, a repository `function`
root, a `glob` of prepared graph files, or a Vitest or Playwright catalog
root. Catalog roots select runner-config projects and explicit
`tests.vitest.projects` / `tests.playwright.projects` entries through those
projects' include paths (`testDir` and `testMatch` for Playwright).
`vitest: true` or `playwright: true` includes that merged set, and a named
list still errors for names present in neither source.
A Vitest config that is not fully read makes the check `incomplete`
([Vitest config forms](../tests.md#vitest-config-forms)), unless the root names
only projects from `tests.vitest.projects`.

Use a callback root to select the function passed at a zero-based argument
position. The required `files` glob or list selects scheduling sites. An
unshadowed global can also be qualified with `window`, `globalThis`, `self` or
`global`.

```yaml
# Partial: under the rule's `options`
roots:
  - callbackOf: { global: setTimeout, argument: 0 }
    files: web/**
targets:
  - global: fetch
  - global: setTimeout
traversal: transitive
```

Pass an inline function, local function binding or imported function. An
unresolved argument reports `unknown call` at the scheduler unless
`unknownCalls: ignore` is set. Move requests to an explicit user action
and keep the timer callback limited to local state.

The executable examples below use a `glob` root so they do not need a runner
catalog. Catalog roots belong in a repository that already configures
`tests.vitest` or `tests.playwright`.

```yaml
rules:
  - rule: forbidden-calls
    scope: repository
    options:
      roots:
        - glob: src/**/*.ts
      traversal: file
      targets:
        - global: setTimeout
```

A `glob` root selects the same prepared file universe without a runner
catalog, for example `glob: e2e/**/*.spec.ts` or a list of patterns. Use
`playwright: true` when the repository already has Playwright `testDir` /
`testMatch` selection paths. The catalog form is configuration, not a snippet
fixture:

```yaml
# Partial: under the rule's `options`
roots:
  - vitest: true
  - playwright: true
```

`options.excludeRoots` removes matching source files from the initial root
collection before call-graph traversal. Patterns are relative to the repository root and accept
one glob or a list, and match the whole repository-relative path (`*` also
crosses `/`), so excluding a directory needs `dir/**` and
`src/mocks/mock-only` does not exclude `src/mocks/mock-only.mock.test.mts`. It
applies to all root selector kinds. If it removes every configured root, the
rule fails with a configuration error; this is intentional, so an exclusion
that empties the root set is never a silent no-op. Excluded root files
can still produce findings when another retained root reaches them. Rule-level
`include` and `exclude` continue to filter findings after traversal; they do
not remove traversal roots.

These filters also retain the prepared graph evidence needed to resolve calls.
For example, a selected provider can return a callback that invokes
`client.get()`, while a caller outside `include` supplies the concrete client.
That incoming call still determines the provider's canonical target, including
when `unknownCalls: ignore` is set. Restricting preparation to the provider or
its forward imports would lose the definite finding. Foreign receiver writes
and acquisition timing can likewise change whether a selected call is known or
unknown; their evidence remains available even when their files cannot report
findings under this application.

`traversal` is `direct`, `file`, or `transitive`; `maxDepth`
caps the selected traversal. `direct` always stops after one call hop. Call
cycles are finite and each distinct reachable call occurrence is reported once.

Transitive source selection shares one breadth-first traversal across expanded
roots with ordinary reachability, and groups mocked roots by their declaring
file without constructing per-root call traces. At `maxDepth: N`, only call
sites whose owners are fewer than N call hops from a root are selected.
Source prerequisite checks follow the runtime import closure independently of
`maxDepth`, honoring root-local mock boundaries. A parse-failed required source
behind a re-export barrel reports `incomplete` with its path, even when the
barrel chain exceeds the call-hop limit. Healthy prerequisites remain complete.

Parallel file analysis retains every call occurrence. The graph assembles
the combined occurrence vector at its final length and takes ownership of
that allocation. Refinement copies original records only for its fixed set of
admitted sites. Incoming arguments still include known callers and constructors,
and the visit budget still uses the full occurrence count.

`traversal` defaults to `direct`, `unknownCalls` defaults to `finding`, and
`invocations` defaults to `call`. An omitted `maxDepth` is unbounded for
`file` and `transitive` traversal. `targets` must be non-empty unless
`unknownCalls: finding` is selected (including the default).

Most selectors use one key. A callback root requires two sibling keys,
`callbackOf` and `files`. These are the accepted shapes:

```yaml
# Partial: under the rule's `options`
roots:
  - callbackOf: { global: setTimeout, argument: 0 }
    files: web/**
  - file: src/entry.mts
  - module: src/startup.mts
  - function: { file: src/jobs.mts, symbol: runJob }
  - glob: e2e/**/*.spec.ts
  - vitest: [unit, integration]
  - playwright: true
excludeRoots: ["**/*.mock.test.*"]
targets:
  - global: setTimeout
  - exact: page.waitForTimeout
  - terminal: waitForTimeout
  - moduleExport: { module: "node:timers/promises", export: setTimeout }
  - function: { file: src/clock.mts, symbol: sleep }
invocations: [call, construct]
```

## Targets

Targets may select a global name, an exact source spelling, a terminal member
name, an imported module export, or a canonical repository function. Static
named imports, aliases, re-exports, and static namespace members such as
`import * as timers from "node:timers/promises"; timers.setTimeout()` are
resolved. Import specifiers resolve the way the import graph resolves them,
including workspace package names such as `@scope/pkg`, their `exports`
subpaths, and package `imports` (`#name`), so a call through a workspace package
reaches the package source. A specifier that resolves nowhere, such as an
external package outside the repository, stays a `moduleExport` target. Use `function` when
a repository target must remain stable through a barrel, a workspace package
name, or an import alias. Use `exact` for a full source spelling that the graph
records as unknown. Use `terminal` for the last member name, including
unresolved receivers such as typed callback parameters, renamed bindings,
`this`, static computed members, and chained receivers whose source spelling
ends in that member. Dynamic computed access (`page[method]()`) is not guessed.

A `global` target also matches the same call through the global object:
`global: setTimeout` reports `setTimeout()`, `window.setTimeout()`,
`globalThis.setTimeout()`, `self.setTimeout()` and `global.setTimeout()`, and
`global: Math.random` reports `globalThis.Math.random()`. A local variable,
parameter or import named `window` shadows the object, so a call on it does not
match.

For transitive traversal, a root's top-level `vi.mock` or `jest.mock` can
replace a module boundary. For a local module, the mock and the import must
resolve to the same file. An automock can stop
the walk at that file when no adjacent manual mock or module-scope call requires
a fallback. A proven inline factory stops it there and adds the factory
and replacement callables to the walk, so forbidden calls in the replacement
still report. The mock applies only to the root file that declares it; another
root still follows the real implementation. Suppressions apply at the reported
source line as usual. Factories registered with `vi.mock` or `jest.mock` are
always included for the declaring root, including registrations inside uncalled
helpers: `vi.mock` is hoisted regardless of its position.
Only top-level registrations can prove full replacement; a nested mock keeps
the real implementation reachable. Other registrations, including `vi.doMock`, include their
factories only when the registration owner is reachable, using the normal call
graph and `maxDepth`. An uncalled helper containing `vi.doMock` therefore adds no
factory findings for a module or function root. File roots intentionally select
all callables in the file.

Factory-less mocks can load an adjacent `__mocks__/<basename>` implementation;
its callables remain selected, and the real implementation is conservatively
retained too. Deriving an automock also evaluates the real module and its runtime
dependencies. Their module-scope calls remain selected through the prepared
import and call graph; any such calls or incomplete module facts keep the real
implementation reachable. An ordinary automock with no manual replacement and
no module-scope calls can still remove findings inside its replaced functions.
Dynamic `eval` or `Function` code in the root also retains the real module,
because its loader activity cannot be proven from the call graph.

Use a string literal or `import('pkg')` as the first argument of a top-level
`vi.mock` or `jest.mock`. Type arguments on the mock are fine. A dynamic
specifier or an import with options such as `import('pkg', { with: { type: 'json' } })`
keeps the real implementation reachable. So do conditional or conflicting
registrations, `vi.doMock`, opaque factories and partial mocks that use
`importActual`, `requireActual` or `importOriginal`.

A parameterless inline factory can return an object directly or end a block
with a return. Parentheses, `as` and `satisfies` are fine. Use static keys and
literal values, functions, nested objects, arrays or `vi.fn(...)` / `jest.fn(...)`
with arguments of those forms. For example, `vi.fn(() => ({}))` works here.
Calling a helper to produce the argument (`vi.fn(make())`) keeps the real code
reachable.

The factory can also use a top-level `const` from `vi.hoisted` or `jest.hoisted`.
Return the binding, spread it into the result, or use it as a property value
(including `default`). Plain object destructuring works, including renaming:

```ts
const { analyzeProject, other: renamed } = vi.hoisted(() => ({
  analyzeProject: vi.fn<() => void>(),
  other: vi.fn(),
}))
vi.mock(import('external-analyzer'), () => ({ analyzeProject, other: renamed }))
```

Use a synchronous, parameterless arrow that returns an object directly or
in a single `return` statement. The entire object must contain only literals,
nested objects or `vi.fn` / `jest.fn` calls with arguments from that same set.
Type arguments are fine. A callback inside a hoisted `vi.fn`, another call
such as `make()`, or a spread inside the initializer prevents proof.

Destructure an existing key without a default, computed key or rest binding.
A member read such as `analyzeProject: mocks.analyzeProject` keeps the real
code reachable even when `mocks` is a hoisted object. So do ordinary captured
replacement values, spreads of other bindings, `let`, `var` and reassignment.

Calls to unmodeled external or global
functions or unresolved captured imports inside a factory cannot prove
isolation and retain the real code. Repository helpers with runtime imports,
module loads or incomplete facts also remain uncertain; the call proof does not
evaluate dependency initializers or imported getter values. Shadowed local `vi`/`jest` objects are
not framework mocks. These boundaries affect this rule's transitive selection,
not the canonical graph or other call-graph consumers.

A root that fully mocks the module owning a forbidden export does not report
calls that reach that export only through the mocked module. The mock specifier
is resolved the same way as an import: relative specifiers and package names
(including a workspace package such as `no-mistakes` and an export such as
`analyzeProject`) are the same module when they resolve to the same file. An
unresolved package specifier matches that same specifier. This holds for
external packages and factory mocks too. For example, an inline replacement
can call a local helper that simply returns an empty object. A call is kept when
the mock names a different module, or when any import path from the call to the
export avoids the mocked module (a package subpath or direct file import that
skips a mocked package entry). Calls in the file that declares the mock stay
reported, including a direct import of the mocked export next to `vi.mock`:
keeping that finding prefers recall over assuming the hoisted mock replaced
that binding. The same full-mock proof applies to `jest.mock`. These boundaries
still affect only this rule's transitive selection, not the canonical graph.

Static external namespace and default-import chains such as `ns.a.b()` expose
their full module export path. Select `{ module: some-pkg, export: a.b }` for
a namespace import or `export: default.a.b` for a default import. This names
the target without proving the package's implementation. An unmatched opaque
multi-member chain admitted by the import resolver still reports `unknown call`
by default, including direct aliases of the complete callee.
`unknownCalls: ignore` suppresses that fallback. Configured selector
matches remain definite findings. One-member calls and repository resolution
keep their existing behavior. This distinction preserves diagnostics when the
shared graph gains more precise external target names.

A callable declared in a TypeScript `namespace` body has the scope of its own
name, as it does everywhere the graph names a scope, so `symbol: Twin` selects
`new A.Twin()` and `new B.Twin()` alike when two namespaces of one file both
declare `Twin`. The `Call` edge keeps the exact declaration, and
`unconstructed-error-class` reads that edge, but a `function` selector carries a
file and a symbol and no namespace path.

A class's `extends` clause is not a call. `class Child extends Base {}` never
matches a target naming `Base`, whether `function` or `construct`; only `new Base()`
does. Other rules that read the class hierarchy, such as
[`unconstructed-error-class`](unconstructed-error-class.md), share this call
graph without changing what `forbidden-calls` reports.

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

## Analysis

Mock-boundary preparation retains call-site postings only for modules mocked by
the selected roots. It still follows intermediate re-export modules, and shares
resolver memoization across roots for the request.

### Effort

Runs at `max` only. Configuring `effort: low` is accepted: `check` emits an analysis warning (requested effort low; effective effort max because this rule has no low implementation) and runs the rule at `max`.

### Unanalyzable inputs

A call the rule cannot judge is reported with a target that starts `unknown `:

- `unknownCalls: finding` is the default and reports unresolved dynamic calls that match no `exact` or `terminal` selector.
- `unknownCalls: ignore` omits those unmatched calls.
- `unknownArguments` defaults to `finding`, so a call whose arguments cannot be evaluated is reported.

`options.unanalyzable` decides what such a report does: `report` (default) fails, `advise` lists it as an advisory, and `ignore` omits it. Definite matches of a configured selector remain findings under every value. See below for the full description.

## Unknown calls and suppression

Callback refinement bounds repeated visits by the number of admitted call sites,
not unrelated known calls. A final pass disables parameter refinement when the
bound is exhausted; unresolved calls still follow `unknownCalls` (a finding by
default), so a cyclic callback cannot silently become clean.

`unknownCalls: ignore` omits unresolved dynamic calls that do not match an
`exact` or `terminal` selector. The default, `finding`, reports remaining
unknown calls as explicit policy findings. Configuration errors, such as an
invalid root, selector, or a requested root that fails to parse, are never
suppressible.
Unrelated files that fail to parse are ignored unless they are selected as a
root. Source findings honor ordinary `no-mistakes-disable-file`,
`no-mistakes-disable-line`, and `no-mistakes-disable-next-line` directives.

```ts
// no-mistakes-disable-next-line forbidden-calls: test intentionally verifies timer integration
setTimeout(complete, 1);
```

Counterexample: configuring a root without a target while explicitly setting
`unknownCalls: ignore` is invalid; suppressions cannot hide that error.

### Open receiver hierarchies

Instance calls through `this.<member>()` on an exported class—or on a base
class with an exported descendant—can be overridden by subclasses outside the
file, so the shared call graph keeps an unknown receiver alternative for
overridable members alongside the lexical target.

- **Public and protected methods** report `unknown call` under the default
  `unknownCalls: finding` whenever an external subclass can inherit or reach
  the calling method. Under `traversal: transitive` with
  `unknownCalls: ignore`, resolved cross-file overrides in the repository still
  produce definite findings if they reach a configured target.
- **TypeScript `private` method vs. overridable call from a `private` method**:
  visibility is checked on the *target* member, not the caller. In
  `test-cases/rules/queue-no-enqueue-in-transaction/fixture/open-receivers/src/private.ts`,
  `Internal.run()` calling `private helper()` stays statically resolved,
  whereas `Extensible.invoke()` (itself `private`) calling `protected helper()`
  still dispatches through an overridable method and reports `unknown call`.
- **Mixed-language JavaScript overrides**: TypeScript `private` is erased at
  runtime, so a JavaScript subclass (`.js`, `.mjs`, `.cjs`, `.jsx`) can
  override a TypeScript `private` method. Rather than marking every exported
  TypeScript class open, the call graph adds explicit cross-file subclass
  evidence when a JavaScript descendant in the repository overrides the member
  (via a method, accessor, or initialized field) or exports an open JavaScript
  descendant. TypeScript-only hierarchies and ECMAScript `#private` methods
  remain unaffected. See
  `test-cases/rules/queue-no-enqueue-in-transaction/fixture/mixed-language-receivers/`.

Command on the saved `open-receivers` fixture:

```sh
no-mistakes check --root test-cases/rules/queue-no-enqueue-in-transaction/fixture/open-receivers --config forbidden.yml --format json
```

The command exits `1` with five `unknown call` findings. Each has the fields
`rule`, `file`, `line`, `import`, `target` and `message`; the message is
`forbidden call: unknown call; call a statically imported function with literal arguments so the rule can check it`.

| `file` | `line` | `import` | Call |
| --- | --- | --- | --- |
| `src/native.mjs` | 3 | `<unknown>` | `this.#helper()` (ECMAScript private) |
| `src/private.ts` | 8 | `this.helper` | protected `helper()` in `private invoke()` |
| `src/private.ts` | 25 | `<unknown>` | computed `this['helper']()` |
| `src/private.ts` | 30 | `<unknown>` | `this.#helper()` (ECMAScript private) |
| `src/private.ts` | 35 | `this.helper` | public `helper()` in `Public.run()` |

The private `helper()` call in `Internal.run()` stays clean.

## Counterexample

```ts
// src/timers.ts
setTimeout(() => {}, 0);
```

## Fix

Use a statically resolved approved wrapper, or narrow the rule
application to the layer where the call is forbidden. For an `unknown call`,
rewrite dynamic invocation to a statically resolved call when possible; set
`unknownCalls: ignore` only if the application intentionally permits unmatched
dynamic calls, including calls through an injected clock or callback. Do not add
a textual allowlist for aliases or namespace imports:
configure the canonical target.

## Related rules

[`forbidden-dependencies`](forbidden-dependencies.md) protects module
reachability; `forbidden-calls` protects the binding-aware invocation boundary
inside those modules.

## Bounded argument predicates

A target can add `whenArguments.all` to require literal argument conditions after
its ordinary binding-aware selector matches. Positions are zero-based. Each
predicate selects the argument itself or one literal `property`, then uses exactly
one of `equals`, `arrayIncludes`, or `arrayExcludes` with a string, finite number,
boolean, or null. Conditions are conjunctive.

```yaml
# Partial: in the rule's entry
options:
  unknownArguments: finding
  targets:
    - moduleExport: { module: 'node:child_process', export: execFile }
      whenArguments:
        all:
          - position: 1
            arrayIncludes: check
          - position: 1
            arrayExcludes: --root
          - position: 2
            property: cwd
            equals: /workspace
```

This reports matching calls that launch checks against the live workspace without
an explicit fixture root. Add `--root` to the literal argument array, use a fixture
working directory, or remove the forbidden invocation. Existing suppression
comments work unchanged. Imported aliases and static namespace members retain the
same canonical target matching as target-only applications.

Literal expressions and direct immutable scalar aliases are supported. Arrays
and options objects require closed ownership: mutation, export/re-export, escape,
captured carriers, uses inside loops, unsupported destructuring, dynamic expressions,
and spreads produce unknown facts. In an array literal the fixed prefix before
the first spread stays known. With `unknownArguments: ignore`, a predicate
`{ position: 0, arrayIncludes: banned }` now reports `call(["banned", ...rest])`.
The check stops at the first spread, so `call([...rest, "banned"])` remains
unknown. An unmatched prefix cannot establish `arrayExcludes`.
`const` and `as const` do not freeze mutable contents. Missing arguments/properties
and known incompatible shapes do not match. Unknown values never count as proof
of array exclusion. `unknownArguments: finding` (the default) reports otherwise
matching uncertain calls; `ignore` explicitly opts out. This is independent of
`unknownCalls`, which still governs unresolved callees.

Limits are 16 predicates, 32 positions, 128-byte property names, 4096-byte strings,
and bounded depth and projection/reference work. Exhaustion produces unknown.
Argument facts are requested only when a target declares these predicates and
share the existing request's source inventory and parse. Target-only checks do
not collect argument summaries.

Argument evidence is collected only for files accepted by applications with
`whenArguments`, using the same project, include, and exclude filters as findings.
Other call graph consumers retain their requested facts.

Large branching receiver-provider histories can exceed the per-file value-flow
work budget. The check then reports the file as `incomplete`, with a reason and
repair hint, and emits no definitive findings from the incomplete graph. Use a
narrower analysis root that omits generated assets or simplify shared receiver
mutations. Rule include/exclude filters do not remove full-graph evidence.
See [check prerequisites](../docs/cli/check.md).

For a source tree use `moduleExport: { module: "src/api/client/**", export: "*" }`.
Only a trailing
`/**` or a file extension enables repository path matching. Use
`src/api/client/topics.ts` for one file. Exact import spellings such as
`./topics` still match. A bare `events` selects the package. Use `events/**`
to select that repository directory. The graph follows re-exports to
the defining file. A named export selects the imported name before any local
alias. Missing relative imports follow `unknownCalls` for module targets.
