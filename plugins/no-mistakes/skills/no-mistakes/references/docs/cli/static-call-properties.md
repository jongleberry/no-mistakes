# `no-mistakes static-call-properties`

Return the static value of named properties of the object passed to named
constructors and functions in the given TS/JS files.

```sh
no-mistakes static-call-properties src/settings.ts --callee Setting --property key --format json
no-mistakes static-call-properties src/settings.ts --callee 'Setting=@app/settings' --property key --format json
no-mistakes static-call-properties src/routes.ts --callee defineRoute --argument 1 --property path --property name --format json
```

At least one `FILE`, `--callee` and `--property` are required. Files are relative
to `--root` (default: the current directory) or absolute.

- `--callee <NAME[=MODULE]>`: a function or constructor. Repeatable. `new Name(…)`
  and `Name(…)` both match.
- `--property <NAME>`: a top-level property of the object argument. Repeatable.
  Every matching call returns one row per property.
- `--argument <INDEX>`: the zero-based position of the object argument. Default 0.

## Which calls match

Without `=MODULE`, the callee must be written as that identifier, whatever it is
bound to: `Name(…)`, not `ns.Name(…)` and not an alias of `Name`.

With `=MODULE`, the callee must be bound to the export `NAME` of that module:

- `import { Name }`, `import { Name as Alias }`, `ns.Name` and `ns['Name']` of
  `import * as ns`, `import ns = require()`, `await import()` or `require()`
  (including one made by `createRequire` of `module` or `node:module`), and
  destructuring of any of those, nested patterns and rest bindings included. A
  `require` that the file only declares (`declare const require`,
  `declare function require`, also inside `declare global` or a namespace) is
  still Node's.
- A variable initialized from one of those, such as `const Alias = ns?.Name`.
- Through parentheses, `as`, `!`, `satisfies`, type arguments, an optional chain,
  a comma expression or an assignment.
- A local binding that shadows the import does not match, and neither does the
  same name from another module.
- `MODULE` is compared with the specifier as written. It is not resolved, so pass
  one `--callee` for each spelling, such as `./settings` and `../settings`.
- A default import is the export `default`: `--callee 'default=@app/settings'`.

A call that may or may not be the callee is returned with `unresolved-callee`:

- one branch of a conditional, `||` or `&&`, or an awaited value;
- a variable that is written after its declaration, whether by assignment,
  destructuring, a `for` loop, `++` or a compound or logical assignment;
- `ns[key]` with a key that is not static, or a member of a default import, also
  through `const { default: { Name } } = …`;
- a variable in a cycle of assignments that reaches one of the forms above.

`.call`, `.apply` and `.bind`, also written `['call']`, return `indirect-call`. A
module export that is really named `call`, `apply` or `bind` is a direct call
when you request that name.

## Not covered

These calls return no row with `=MODULE`. Without it, a callee written as the
identifier `NAME` still matches.

- `super(…)`, tagged templates, `Reflect.construct` and `Reflect.apply`.
- A re-export through another module: request the specifier the file imports from.
- `module.require()`, a `createRequire` loader bound to any name but `require`,
  and a `createRequire` that is not imported from `module` or `node:module`.
- A value that one file does not trace: the result of a call (`.bind` included),
  an array element or array destructuring, a member of a local object, a class
  field, a parameter (also one with a default), a loop variable and the argument
  of a `.then` callback.

## Values

A value is a string literal, a template without substitutions, or a `const` in the
same file holding one, including shorthand `{ key }` and `as const`. Quoted keys,
`['key']` and `[constant]` name the property. A duplicate key takes the last
value, and an explicit property after a spread replaces what the spread supplied.

Otherwise the row has a `reason` in place of `value`:

| `reason` | Meaning |
| --- | --- |
| `unresolved-callee` | The call may be to this callee, but one file does not prove it. |
| `indirect-call` | Called through `.call`, `.apply` or `.bind`. |
| `missing-argument` | The call has no argument at that position. |
| `spread-argument` | A spread is at or before that position. |
| `imported-value` | The argument or the value comes from another module. |
| `not-object-literal` | The argument is not an object literal. |
| `missing-property` | The object does not define the property. |
| `spread` | A spread may supply or replace the property. |
| `computed-key` | A computed key that is not static may be the property. |
| `prototype` | `__proto__` may supply the property. |
| `method`, `getter`, `setter` | The property is a function, or is computed when read. |
| `not-static-string` | Any other value, including a `let`, a parameter, a number or a template with substitutions. |

## Output

```json
{
  "calls": [
    { "file": "src/settings.ts", "line": 3, "callee": "Setting", "property": "key", "value": "uploads" },
    { "file": "src/settings.ts", "line": 7, "callee": "Setting", "property": "key", "reason": "spread" }
  ],
  "partial": false,
  "incompleteFiles": []
}
```

Rows are sorted by file, then by position in the file, then by property. `file` is
root-relative; a file outside the root keeps its absolute path. `line` is where
the call starts. A row from a `--callee` with a module also has `from`.

`incompleteFiles` lists each requested file that was not fully read, with
`partial: true`:

| `reason` | Meaning |
| --- | --- |
| `operational-error` | The file could not be read. |
| `parse-error` | The parser reported an error. Calls it recovered are still listed; after an unrecoverable error there are none. |
| `unsupported-file` | Not a TS or JS source file. |
| `missing-facts` | The file was requested but not analyzed. |

A `.js` file that contains JSX is not read: it is listed in `incompleteFiles` with
`parse-error`. Give the file the `.jsx` or `.tsx` extension.

A `.d.ts` file has no runtime calls. The command exits 0 either way, so check
`partial` and each row's `reason` before treating the list as complete.

`--format human` prints `file:line callee property "value"` or `[reason]`;
`--format paths` prints the files that have a row. Omitted `--format` is human
when stdout is a terminal and JSON otherwise. `--json` is `--format json`.

Node API: `staticCallProperties({ files, callees: [{ name, from }], argument,
properties, root })`, or a `{ type: "staticCallProperties", files, callees,
properties }` report in `analyzeProject()`, which shares the parse with the
other reports.
