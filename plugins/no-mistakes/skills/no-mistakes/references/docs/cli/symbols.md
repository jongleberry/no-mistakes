# `no-mistakes symbols`

Print named exports and imports for TS/JS files.

```sh
no-mistakes symbols src/api.mts --include both --format json
no-mistakes symbols src/api.mts --mode signature-impact --symbol handler --format json
```

Use this before editing public APIs, replacing imports, or asking who consumes a
symbol with `dependents FILE#SYMBOL`.

Usage:

```sh
no-mistakes symbols <FILE>... [--root <PATH>] [--tsconfig <FILE>] [--config <FILE>]
  [--kind <KIND>]... [--include exports|imports|both]
  [--mode list|signature-impact] [--symbol <SYMBOL>]
```

Node callers can import `SymbolsMode` and `SymbolsInclude` from `no-mistakes`.

Key options: `--root`, `--tsconfig`, `--config`, repeatable `--kind`, `--include
exports|imports|both` (default `exports`), `--mode` (default `list`), `--symbol`,
`--format`, `--json`, and `--timings`. Omitted `--tsconfig` uses the config
that owns each file among the discovered configs; otherwise the root tsconfig.
Pass `--tsconfig <FILE>` only to force that one config.
Omitted `--format` is human when stdout is a terminal and JSON otherwise.

`.tsx`, `.jsx`, `.js`, `.mjs` and `.cjs` files may contain JSX. `.ts`, `.mts` and
`.cts` files may not.

| Option | Default | Description |
| --- | --- | --- |
| `--config <FILE>` | auto-detected | Path to `.no-mistakes.yml` config. |

## Signature impact

Use signature-impact mode before changing a function export signature:

```sh
no-mistakes symbols src/api.mts --mode signature-impact --symbol handler --format json
```

For a TS/JS export rename, check `affectedImports ?? []` for additional
sorted, unique file paths with a matching import, including unused aliases
and type imports through re-exports. Caller and export files are excluded.
A stable barrel alias may shield a consumer. For wider type propagation,
intersect `dependents` with the owning TypeScript project's file list and
confirm new diagnostics with the compiler.

If a function shares its name with a type import, keep all function callers
and suggested tests in scope. An argument or inferred return type can depend
on the import even when the caller only invokes the function. Signature impact
does not exclude calls on that basis.

A parsed file may also appear in both callers and `unanalyzed` with the reason
`Cannot determine whether this import reads the type or the same-named function`.
Inspect the import and computed namespace member in that file. Keep the
possible caller until you can identify what it reads.

This report groups the symbol definition, export/re-export paths, production
callers, test callers, and suggested focused tests. Signature-impact results
include `unanalyzed`, an array of `{ file, reason }` records. Unrelated failures
with retained source are reported there with an `unanalyzed-files` warning. Source text is decoded
lossily before analysis. A failure is an error when it could change the answer:
the target file, transitive importers of the target and their transitive
dependencies, or a raw occurrence of the requested symbol or a known export
alias in retained source. Imports or re-exports of these names through an opaque failed module
also fail conservatively, even when that module's link to the target is unknown.
Failures without retained source also fail conservatively: missing import edges
cannot establish independence when the file could not be read.
For an ordinary C# member, a caller without `possible` has a receiver type
visible in source. Namespace and containing-type identity decide that match;
a same-named type elsewhere does not. Keep every `possible` caller in the
review set. Check the base list in each declaring file for missing or
ambiguous types. Calls through overrides depend on the base signature. A
public member with the same parameter list (with or without `new`) or a public
property hides it. Overloads with different or unreadable parameters and
non-public hiding declarations (such as `protected new`) stay possible. For
default interface methods, check the interface used at the call site.
For a C# extension method, check callers marked `possible: true` in JSON
or `(possible)` in text. Keep them in the review set. The method name and
argument count match a visible extension overload through a namespace import,
global using, or the same or an enclosing namespace. Check the receiver
before editing. Only a known accessible instance method suppresses a match.
Check enclosing types, then namespaces and their parents before imports.
Check conditional global imports in other files and argument types too.
An instance overload with the same argument count may be inapplicable. A method
on another type with the same name does not suppress the call. For a
possible call in an `#if` branch, verify the build symbols for the target.
Confirmed callers omit the flag. Run `suggestedTests` even when a test is
reachable only through a possible caller. Suggestions have no `possible` field.

Reproduce the C# example from the no-mistakes checkout with this command.

```sh
no-mistakes symbols Lib/Measure.cs --root fixtures/symbols/extension-visibility --mode signature-impact --symbol Read --format json | jq -c .suggestedTests
```

Before the visibility fix, this printed `[]`. After the fix it prints:

```json
[{"file":"Tests/ReadingTests.cs","depth":1,"via":["dotnet-ref"]},{"file":"Tests/WrapperTests.cs","depth":2,"via":["dotnet-ref"]}]
```

The default `symbols` output is unchanged unless `--mode signature-impact` is set.
Unrelated failures return exit 0; potentially relevant failures return exit 2.
Use JSON or YAML to inspect completeness before consuming `--format paths`.

For Rust, a warning of the type `unread-include` names code that compiles a file
which cannot be told, or a re-export that cannot be followed. A caller or a test
can then be missing: open the file that the warning names before you change the
signature. `--format paths` leaves the warnings out.

Node API: `symbols(options)`.

## Language files

For a configured Swift, .NET, Python, Go, Rust, Rails, PHP, Java, Kotlin,
Elixir, or Dart file, `symbols` lists declarations from the same language facts
that build the canonical graph across CLI, standalone N-API, and batched
`analyzeProject()`. Rust, Swift, and .NET emit accurate declaration kinds
(`function`, `struct`, `class`, `enum`, `interface`, `type`, `const`, `let`,
`var`, `module`, `macro`, `property`, `delegate`, `re-export`) so `--kind`
filtering works on them, and support `--mode signature-impact` using language
reference facts. Other language frontends still emit `kind: "declaration"` (so
`--kind` returns no exports for them) and reject `--mode signature-impact`.
`--include imports` lists recorded import specifiers, not named bindings. Pass
only language files, or only TypeScript files, in one call. The file must sit
in the configured `tests.*.packages`, `modules`, `apps`, or `dotnet.projects`
list. `Package.swift` is not a symbol target. A language file outside that list
errors.

For Rust, pass `--symbol Printer::emit` to select a trait method. When
`ambiguous` is true, use [the candidate lists](../../symbols.md#rust-members)
instead of relying on the single compatibility field `definition`.
