# `no-mistakes symbols` — full reference

For a mixed TS/JS list request, read JSON or YAML stdout even on a nonzero
exit. Use `files` for the usable answers and `unanalyzed[].file` and
`unanalyzed[].reason` to locate each error. Fix those files and repeat the
request. If all fail, read stderr instead.

Find every named export and (optionally) named import of one or more TS/JS files.

For `reExport.namesNotListed: true`, inspect the file at `reExport.resolved`
when available. The wildcard row does not enumerate its exports. Named and
namespace re-exports omit this marker.

## When to use a different tool

- Need files that import this file or symbol → `no-mistakes dependents`, not `no-mistakes symbols`.
- Need files this file imports → `no-mistakes dependencies`, not `no-mistakes symbols`.

## Usage

```
no-mistakes symbols <FILE>... [--root <PATH>] [--tsconfig <FILE>]
        [--kind <KIND>]... [--include exports|imports|both]
        [--mode list|signature-impact] [--symbol <SYMBOL>] [--config <FILE>]
        [--format <FORMAT>] [--json] [-j <N>]
```

## How to invoke

```bash
# What does this file export? (JSON in pipes, human tree on TTY)
no-mistakes symbols src/queues.mts --root /path/to/project

# Both exports and imports — full module surface
no-mistakes symbols src/queues.mts --root /path/to/project --include both

# Only the type-level exports
no-mistakes symbols src/types.mts --root /path/to/project --kind type --kind interface --kind enum

# Just functions
no-mistakes symbols src/utils.mts --root /path/to/project --kind function

# Multiple files at once, JSON output
no-mistakes symbols src/a.mts src/b.mts --root /path/to/project --json

# Signature-changing refactor impact report
no-mistakes symbols src/api.mts --symbol handler --mode signature-impact --json
```

## Flags

| Flag                  | Default                      | Description                                                                                                                                             |
| --------------------- | ---------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `--root <PATH>`       | cwd                          | Project root                                                                                                                                            |
| `--tsconfig <FILE>`   | discovered config, else root | Force one tsconfig. Omit it to use the config that owns each file among the discovered configs; otherwise the root tsconfig                             |
| `--kind <KIND>`       | all                          | Only include exports of this kind (repeatable). Values: `function`, `class`, `const`, `let`, `var`, `type`, `interface`, `enum`, `default`, `re-export`, `struct`, `module`, `macro`, `property`, `delegate` |
| `--include <SECTION>` | `exports`                    | What to emit: `exports`, `imports`, or `both`                                                                                                           |
| `--mode <MODE>`       | `list`                       | `list` keeps the normal symbol listing; `signature-impact` reports definition, exports, callers, and suggested tests for one symbol                     |
| `--symbol <SYMBOL>`   | none                         | Required with `--mode signature-impact`                                                                                                                 |
| `--config <FILE>`     | auto-discovered              | no-mistakes config used to classify tests in `signature-impact`                                                                                         |
| `--format <FORMAT>`   | human (TTY) / json (pipe)    | Output format: `json`, `md`, `yml`, `paths`, `human`                                                                                                    |
| `--json`              | false                        | Shorthand for `--format json`                                                                                                                           |
| `-j / --jobs <N>`     | all cores                    | Worker threads. Honors `RAYON_NUM_THREADS`.                                                                                                             |

## Output

JSON (`--format json` or `--json` or non-TTY):

```json
{
  "roots": ["src/queues.mts"],
  "files": [
    {
      "path": "src/queues.mts",
      "exports": [
        { "name": "sendEmail", "kind": "function", "line": 42 },
        {
          "name": "withRetry",
          "kind": "re-export",
          "line": 3,
          "reExport": {
            "source": "./retry.mts",
            "imported": "withRetry",
            "resolved": "src/retry.mts"
          }
        }
      ],
      "imports": [
        {
          "source": "@systems/_shared",
          "imported": "createQueue",
          "local": "createQueue",
          "line": 1,
          "typeOnly": false,
          "resolved": "packages/_shared/index.mts"
        }
      ]
    }
  ]
}
```

Paths (one entry per line, `path:line:name` — ripgrep `--vimgrep` style):

```
src/queues.mts:42:sendEmail
src/queues.mts:3:withRetry
```

## Notes

- `path` in JSON/YAML output is relative to `--root`
- For re-exports, `reExport.resolved` is the project-relative path of the source module if resolvable; absent for bare npm specifiers
- For imports, `resolved` is similarly project-relative when resolvable; absent for bare specifiers
- Default `--include` is `exports` because the most common question is "what does this module expose?"
- `--kind` filter only applies to exports, not imports
- `--mode signature-impact` requires exactly one file and one exported symbol (supported for TypeScript, Rust, Swift, and .NET)
- Signature-impact callers include files that may read the symbol from a whole
  module, such as `import("x").then()`, `React.lazy()` or a namespace passed on
  as a value, and files that read it outside any function. Such a row has no
  `symbol`; for a whole module, `via` names the import kind
- When a function shares a local name with an imported type, signature impact
  keeps every caller of the function, including calls through barrels and calls
  that never name the type. Check parameters and inferred return types before
  ruling out a caller. Keep the suggested tests in your plan.
- A successfully parsed file can appear in both callers and `unanalyzed` with
  the reason `Cannot determine whether this import reads the type or the same-named function`.
  Inspect that import and any computed namespace access. Treat the file as a
  possible caller until you can establish which member it reads.
- Source text is decoded lossily before parsing. Signature-impact JSON includes
  `unanalyzed: [{ file, reason }]` and an `unanalyzed-files` warning for unrelated
  failures with retained source. Failures that could change the target result are errors:
  the target file, transitive importers of the target and their transitive
  dependencies, and retained source containing the requested symbol or a known
  export alias. Imports or re-exports of those names through opaque failed
  modules also fail conservatively.
  Failures without retained source also fail because missing edges cannot prove
  independence.
- Check `possible` and `warnings` before changing a native member. C# callers
  without `possible` have a receiver type visible in source; a same-named type
  in another namespace does not satisfy that match. For a possible C# caller,
  check unresolved bases and interfaces in the declaring project's scope,
  the factory overload, or conversions on both branches of a conditional or
  `??` initializer. Follow overrides back to the base signature. A public
  member with the same parameter list (with or without `new`) or a public
  property hides it; overloads with different or unreadable parameters and
  non-public hiding (such as `protected new`) stay possible. Check default
  methods through the interface receiver.
  Framework and package receivers are not callers of same-named source methods,
  and an array receiver is not its element type.
  For Swift, check shadowing in extensions and compare receiver types when
  files declare the same name. Query the type name for Swift construction sites.
- In signature-impact mode, `--format paths` emits only suggested test files
- TSX/JSX files are auto-detected by extension and parsed with the appropriate grammar
- Only top-level statements are walked — nested or conditional exports are not surfaced

## Rust members

```bash
no-mistakes symbols src/parser.rs --root . --mode signature-impact --symbol parse --format json
no-mistakes call-sites src/parser.rs Parser::parse --root . --format json
```

Pass `Type::method` or `Trait::method` in either command or in the Node
`symbol` or `exportName` option. For `ambiguous: true`, inspect every
`candidates[].symbol`, declaration `line` and `references` entry. Keep
references marked `uncertain` when planning a change. Top-level callers
combine matches and the legacy `definition` shows just one declaration.

Read each Rust candidate's references by file and line. A line appears
once per candidate. If any occurrence on that line is confirmed for that
candidate, the entry has `uncertain: false`. Other occurrences on the same
line may still need inspection.
