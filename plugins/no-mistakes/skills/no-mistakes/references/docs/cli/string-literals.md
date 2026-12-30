# `no-mistakes string-literals`

Return the static string values in the given TS/JS files.

```sh
no-mistakes string-literals src/menu.tsx src/routes.ts --format json
no-mistakes string-literals src/menu.tsx --pattern '(?:nav|settings)\.[A-Za-z0-9_.]+' --format json
no-mistakes string-literals src/menu.tsx --prefix nav. --prefix settings. --format json
```

At least one `FILE` is required, relative to `--root` (default: the current
directory) or absolute. To read what a route loads, pass the entry file and the
paths from `no-mistakes dependencies <entry> --format paths`, which does not list
the entry itself:

```sh
no-mistakes string-literals app/page.tsx $(no-mistakes dependencies app/page.tsx --format paths) --format json
```

## Filters

With no filter, every value is returned.

- `--pattern <REGEX>`: a Rust regular expression that must match the whole value,
  as if written between `\A(?:` and `)\z`. It is the syntax of
  `github-actions-cache-setup-policy`'s `keyPattern`. A sentence that only
  mentions a match is not returned.
- `--prefix <PREFIX>`: keep values that start with this text. Repeatable; any one
  prefix is enough.

With both, a value must satisfy both. An empty or invalid pattern, or an empty
prefix, is an error before any file is read.

## Output

```json
{
  "literals": [{ "file": "src/menu.tsx", "line": 3, "value": "nav.home" }],
  "partial": false,
  "incompleteFiles": []
}
```

Rows are sorted by file, then by position in the file. Each occurrence is its own
row. `file` is root-relative; a file outside the root keeps its absolute path.
`line` is where the literal starts. `value` has escapes decoded, including
character references in JSX attributes. A lone surrogate is written as `\udxxx`.
Line breaks in a template are `\n`.

`incompleteFiles` lists each requested file that was not fully read, with
`partial: true`:

| `reason` | Meaning |
| --- | --- |
| `operational-error` | The file could not be read. |
| `parse-error` | The parser reported an error. Values it recovered are still listed; after an unrecoverable error there are none. |
| `unsupported-file` | Not a TS or JS source file. |
| `missing-facts` | The file was requested but not analyzed. |

Do not treat a value as absent from a listed file. The command exits 0 either
way, so check `partial`.

`.js`, `.mjs` and `.cjs` files may contain JSX. In a TypeScript file it needs the
`.tsx` extension.

## What is a value

Included: string literals and templates without substitutions in TS, JS and JSX,
including JSX attribute values, quoted and computed object keys, quoted class and
enum member names, enum values, default values, and `'x' as const`. Each operand
of a concatenation is listed on its own, as is a literal inside a template
substitution. A template with substitutions is not listed.

Excluded: comments, JSX text, regular expressions, directives such as
`'use client'`, and:

- Module specifiers: `import`, `export ... from`, `export * as 'x'`, renamed
  export names, `import x = require('x')`, a static `import('x')` or
  `require('x')` and import attributes. A specifier inside a larger expression,
  such as `import(flag ? './a' : './b')`, is listed.
- `require('x')` stays listed in a file that binds `require` itself, or assigns
  it, unless it is Node's `createRequire`. The shorthand object assignment
  `({ require } = deps)` is not seen as an assignment.
- Type-only positions: literal types, type arguments, interface and type alias
  members, `declare` statements and fields, `declare module` / `declare global`,
  and every `.d.ts` file.

Every other position is listed, including `require.resolve('x')`,
`jest.mock('x')`, `new URL('./x', import.meta.url)`, `obj['x']`, tagged
templates and abstract member names.

Key options: `--pattern`, `--prefix`, `--root`, `--format` and `--json`.
`--format compact-json` emits opt-in compact JSON v1 (`compactVersion: 1`) with
consecutive `literals` runs grouped as `{ file, items: [{ line, value }] }`.
`--format human` prints `file:line "value"`; `--format paths` prints the files
that have a row. Omitted `--format` is human when stdout is a terminal and JSON
otherwise.

Node API: `stringLiterals({ files, pattern, prefixes, root, format })`, or a
`{ type: "stringLiterals", files, format }` report in `analyzeProject()`, which
shares the parse with the other reports.
