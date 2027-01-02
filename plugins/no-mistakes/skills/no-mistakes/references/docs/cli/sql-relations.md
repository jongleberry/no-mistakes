# `no-mistakes sql-relations`

Code often builds SQL in one place and runs it in another: a helper returns a
join, a condition or a whole statement, and the file that writes it never calls
an executor. A rule about which code may name which table has to read those
templates too. This query reads every tagged template of a trusted SQL tag in
the given files, every constant selected with `--sql-constant`, and, when
executor options are configured, every SQL argument passed to those named
executors, returning the relations they name as the SQL parser sees them.

```sh
no-mistakes sql-relations src/builders.ts --sql-tag '@example/db#sql' --format json
no-mistakes sql-relations src/queries.ts --import-specifier '@example/db' --format json
no-mistakes sql-relations src/queries.ts --sql-tag '@example/db#sql' --import-specifier '@example/db' --relation items
```

At least one `FILE` and at least one of `--sql-tag`, `--sql-constant` or `--import-specifier` are
required. Files are relative to `--root` (default: the current directory) or
absolute.

## Inventory exported constants

```sh
no-mistakes sql-relations src/queries.mts --sql-constant 'src/queries.mts#insertItem' --json
```

Pass `sqlConstants: [{ module: "src/queries.mts", name: "insertItem" }]` to
`sqlRelations` or its `analyzeProject` report. Repeat the flag or list more
selectors for additional exports. The module must name an exact TS/JS input
file relative to the root or absolute. Use the exported identifier, including
a local export alias. The final `#` separates the name, so paths can contain
`#`. A missing explicit export (including a private binding) fails the CLI
and rejects the Node request with the file and name. Only local `const`
declarations initialized with a quoted string or untagged template qualify.
Re-exports, aliases of other values and call results are ignored.

Rows locate the relation in the declaration. A dynamic table name produces
`dynamic-relation` in `unresolved`. A declaration does not prove execution.
Executor calls are inventoried separately and an imported argument can still
be unresolved at its call site.

## Which templates are read

`--sql-tag <MODULE#NAME>` trusts the export `NAME` of `MODULE` and its subpaths.
Use `MODULE#default` for a default import. Repeat it for more tags. No tag is
trusted without it.

A tag is matched by what its name is bound to, not by its spelling: a renamed
import, `ns.sql` from `import * as ns`, and a `const` alias are trusted. A
relative barrel is matched by the specifier the file imports.

| Tag bound to | Result |
| --- | --- |
| A configured import, namespace member or `const` alias of one | Read. |
| Another import or another export of a tag module, a local function or class, the global `String`, a call of a styling library such as `styled(x)` | Not SQL, nothing reported. |
| A parameter, a reassigned binding, a call result, a destructured or unbound name, `this`, a member or call of a trusted tag | `unknown-tag`. |
| A member that may be the tag: `ns["sql"]`, `ns[key]`, `db.helpers.sql`, or one taken through a `const` alias of an import from a tag module | `unknown-tag`. |
| A call of an imported function, or of a local one in a file that imports a tag module, such as `createSql()` | `unknown-tag`. |

Comments and plain strings are never read as templates. A string or untagged
template selected with `--sql-constant` is read at its declaration, and a
string appended to a trusted template or passed to a configured named executor
is read as executor SQL (see below).

## Named executors

Pass `--import-specifier <MODULE>` to read plain strings, untagged templates,
`const` local strings, and conditional branches passed to executors imported
from that module. When `--sql-tag` is omitted, tagged templates are not checked
and non-SQL tags do not report `unknown-tag`.

| Option | Node API field | Meaning |
| --- | --- | --- |
| `--import-specifier <MODULE>` | `importSpecifier` | Module whose named imports provide configured executors. Required whenever any other executor option is set. |
| `--executor-name <NAME>` | `executorNames` | Repeatable. Replaces the defaults (`query`, `read`, `write`). Mutually exclusive with `--extra-executor-name`. |
| `--extra-executor-name <NAME>` | `extraExecutorNames` | Repeatable. Extends the defaults (`query`, `read`, `write`). Mutually exclusive with `--executor-name`. |
| `--exclude-executor-name <NAME>` | `excludeExecutorNames` | Repeatable. Removes names after replacement/defaults and extras are selected. |
| `--executor-factory-name <NAME>` | `executorFactoryNames` | Repeatable. Named imports whose call result bound to a local is an executor. |
| `--executor-type-name <NAME>` | `executorTypeNames` | Repeatable. Imported type names whose annotated parameters are executors. |

Direct named imports match the exact configured `importSpecifier` module; calls
to another package's export, a local function, or a shadowed parameter with the
same name are ignored. Renamed imports and namespace imports (`import * as db
from "<MODULE>"`) — including `const` aliases of a namespace — read every
selected executor name (`db.<name>(...)` and static `db["<name>"](...)`),
honoring `--executor-name`, `--extra-executor-name`, and
`--exclude-executor-name`. Dynamic computed calls on a configured namespace
(`db[key](...)`) are reported as `unread-argument`. Configured factory results
(`--executor-factory-name`) and typed parameters (`--executor-type-name`) read
direct calls (`client(...)`, `tx(...)`) and `.query(...)` calls
(`client.query(...)`, `tx.query(...)`); other members such as `.read(...)` or
custom `--executor-name` methods on a factory result or typed parameter are not
read as executors.

When a configured executor receives an argument whose SQL cannot be completely
recovered (such as a variable, a call result, string concatenation, an object
argument such as `{ text: "..." }`, a mutated `let` binding, an untagged
template with `${...}` interpolation, zero arguments, or a truncated variant
list), or when a call goes through a conditional or fallback choice where an arm
is not a proven configured executor (such as
`const exec = flag ? query : fallback; exec(...)`), the call line is reported as
`unread-argument`. Any relations already visible in the recovered partial SQL
are still returned. When `--sql-tag` is also set and an executor receives a
trusted SQL tag or builder that stays within this file's templates, `.append()`
calls, and executor calls, that template or builder is read once through the
tag path and does not add a duplicate `unread-argument`. A tagged builder handed
to a helper before it is executed (such as `addConditions(s); await query(s)`)
reports `unread-argument` on the executor call line.

## What is returned

Each template is read on its own, whether or not the file executes it. A
statement is read as it is. A fragment such as a join, a `WHERE` condition, an
`ORDER BY` list or a common table expression is read by completing it into a
statement, without the query that includes it. `.append()` chains that start
from a trusted template are also read joined, on a `const` builder and in one
expression.

```json
{
  "relations": [{ "file": "src/a.ts", "line": 3, "relation": "items", "access": "read" }],
  "qualifiers": [{ "file": "src/a.ts", "line": 9, "qualifier": "items" }],
  "unresolved": [{ "file": "src/a.ts", "line": 12, "reason": "dynamic-relation" }]
}
```

`relation` is `name` or `schema.name`, folded as PostgreSQL folds it: quotes and
aliases do not matter, and only a name that needs quoting is quoted. `access` is
`read`, `write` or `unknown` (for example `LOCK TABLE`). A relation read and
written in one statement has both rows. A common table expression is not a
relation where it is in scope; the same name outside it is. `ALTER TABLE a RENAME
TO b` writes both, with `b` in the schema of `a`. `ALTER VIEW` writes the view,
and `CREATE` or `ALTER POLICY` the policy's table; the other names are reads. The
target of `FOR UPDATE OF`, and of the other row locks, is an alias or a table of
the query and adds no row. `line` is the source line of the
name or qualifier; an escaped `\n` starts no new line. Some unresolved rows give the template's first line.

## Runtime relations

Read `dynamicRelations ?? []` in JSON or Node. A trusted template such as
`` sql`select * from `.append(settings.storage.bucket) `` yields a row with
`file`, the expression's `line`, `memberPath: "settings.storage.bucket"` and
`access: "read"`. A delete through the same path yields `"write"`. A member
interpolated as the entire table identifier can also qualify. Values, partial
identifiers and fragments whose role is unclear stay out of this array.

To preserve a path through an imported helper, repeat
`--sql-identifier-helper './helpers.mts#pick:1'` for each helper or set
`sqlIdentifierHelpers: [{ module: "./helpers.mts", name: "pick", argumentIndex: 1 }]`
in project configuration, Node or a batch report. The module and imported name
must match exactly. The zero-based index selects `settings.table` in
`pick(policy, settings.table)`. A local import alias or immutable alias of
the result works. For a named builder, append directly to the variable
initialized by the tagged template before any other use. An alias of the
builder cannot establish the SQL prefix.

Use the path to look up your application's configuration. No table name is
inferred. Keep handling `unresolved`, including `unread-append` and
`dynamic-relation`. The field is omitted when empty.

## `.append()`

A receiver is a builder when its declaration or any assignment to it, also in a
nested function, is a trusted template. What is appended to a builder is read,
or reported as `unread-append`.

The parts of a chain are one statement. Where a part is not read, the text
around it still gives its relations, each at its own line, and the part stays in
`unresolved`. A table expression of an earlier part is no relation in a later
part that does not parse alone:

```ts
sql`SELECT 1 FROM items item WHERE item.id = ${id} AND `
  .append(versionSql("item"))
  .append(sql` = ${version}`);
```

This returns `items` with `read` at line 1, `unread-append` at line 2, and
`unparsed-template` at lines 1 and 3, because `versionSql` may name more
relations. When every part is read, or the unread ones are imported names or
calls of them, and the joined text parses, the pieces have no
`unparsed-template` row.

What a callback, a loop or a branch appends to a `const` builder may not run, so
the text after it has an unread part there. The appends of the block are also
joined with each other and with the text before the block, as if it ran once:

```ts
ids.forEach((id) => {
  query.append(sql`SELECT item.id, `).append(flag ? sql`TRUE` : sql`FALSE`)
    .append(sql` AS ok FROM items item WHERE item.id = ${id}`);
});
```

This returns `items`, beside the `unparsed-template` rows of the pieces. The same
chain on a builder that is not joined, such as a `let` binding or a parameter,
is read from its own parts.

A template that stops before its statement ends, such as
``sql`SELECT id FROM items WHERE ` ``, gives its relations in the same way,
beside its `unparsed-template` row.

A receiver that cannot be traced, such as a parameter, an object or class
property, an imported or destructured name or a call result, reports
`unread-append` when the file imports from a module of a configured tag, the call
has one argument and that argument is not itself a template that is read.

`qualifiers` are column qualifiers that no relation or alias in the template
binds, so a condition-only fragment `items.deleted_at IS NULL` gives the
qualifier `items` and no relation. A qualifier may be an alias of the query that
includes the fragment.

## Unresolved

SQL with an unresolved row may name relations that are missing from
`relations`. Do not treat a relation as absent from a listed file. The command
exits 0 either way.

| `reason` | Meaning |
| --- | --- |
| `config-error` | Automatic project configuration failed to load. Check `message` on line 1 of each input. Configured helpers are unavailable and rows may be missing. An explicit batch `config` still fails the request. |
| `unreadable-file` | The file could not be read. Line 1. |
| `unsupported-file` | Not a TS or JS source file. Line 1. |
| `parse-error` | The parser reported an error. Templates it recovered are still read. |
| `unknown-tag` | The tag cannot be traced to a configured import or ruled out. |
| `unparsed-template` | The template is not SQL the parser reads, for example a lone word, or a fragment led by a comma (`, tags t`) that may add tables to a `FROM` list and is not joined to its statement. The relations it names before it stops are still returned. |
| `unread-statement` | A statement such as `GRANT`, `COMMENT ON` or `CREATE POLICY` that may name relations this does not collect. Relations it does show are returned. |
| `dynamic-relation` | An interpolation is part of a relation or schema name. A trusted template of the file counts too, unless every value it can be is empty or has whitespace on the side that meets the name: `items${where}` reads `items` when `where` starts with a space, and `events_${month}` is reported. A `const` template that is used as anything but an interpolation or an `.append()` argument (appended to, aliased, passed to a call, exported) may have had text added, so ``events${shard}`` is reported even when `shard` was declared empty. |
| `unread-interpolation` | An interpolation may add a clause, or is a query the text continues (`${query} ORDER BY id`), a whole condition (`WHERE ${cond}`), select list (`SELECT ${columns} FROM`) or sort or grouping list (`ORDER BY ${sort}`), and is not a trusted template of this file. A value compared with something (`id = ${id}`, `BETWEEN ${a} AND ${b}`) is not reported. |
| `unread-append` | `.append()` got a value that cannot be read. |
| `unread-argument` | A configured named executor received an argument whose SQL cannot be completely recovered (for example a variable, call result, concatenation, or interpolated untagged template). Relations visible in the recovered prefix are still returned. |

## `--relation`

Repeatable. Keeps only the named relations; dynamic relations, qualifiers and unresolved rows are
never filtered. Names are read as SQL reads them, so `Items` matches `items` and
`'"Items"'` matches only the quoted name.

| Given | Matches |
| --- | --- |
| `items` | `items` in any schema, or none. |
| `public.items` | `public.items` and unqualified `items`, whose schema depends on `search_path`. Not `other.items`. |

## Limits

- A list led by a comma that is not joined to its statement, such as
  `` sql`, id, title` ``, reports `unparsed-template` although it may only name
  columns: the text alone cannot show whether it adds tables. A list with `ASC`
  or `DESC` is not reported.
- A builder that starts from `ns.sql`, a `const` alias of the tag, or a
  `MODULE#default` import from a module other than `sql-template-strings` is
  not joined with its later `.append()` calls.
  Each piece is read on its own, and one that does not parse alone reports
  `unparsed-template`.
- A `let` builder and a class property are not joined either, except for the
  `.append()` calls of one expression. A piece still gives the relations it names
  itself when it parses alone or only its end is missing, but not when it starts
  with what an earlier piece leaves open, such as `)`.
- An append in a branch, a loop or a function that its `const` builder is
  declared outside of is an unread part of the text after that block. Two such
  blocks are not joined with each other.
- A part that parses alone is also read alone. After
  ``sql`WITH page AS (SELECT id FROM items)` ``, the part
  ``sql` SELECT id FROM page` `` reports the table expression `page` as a relation.
- A name right before an unread part is read as a whole name:
  ``sql`SELECT * FROM items`.append(suffix)`` gives `items`, beside
  `unread-append`. Only in a template that does not parse alone is a name left
  out when it ends in `_` or is inside quotes.
- Without `--import-specifier`, SQL passed to an executor as an ordinary string
  or untagged template, such as ``query(`SELECT * FROM items WHERE id = $1`, [id])``,
  is not read. Pass `--import-specifier` to read named executors, tag the SQL,
  or use the `postgres-*` rules.
- Factory results (`--executor-factory-name`) and typed parameters
  (`--executor-type-name`) only read direct calls and `.query(...)`; `.read(...)`
  and custom `--executor-name` methods on those handles are not read.
- Fragments are not followed into callers in other files.
- A fragment is read on its own, so a common table expression defined by the
  query that includes it is reported as a relation.
- In a file that imports from no module of a configured tag, `.append()` on a
  value that cannot be traced is not reported.
- In a file that does, a one-argument `.append()` on an untraced value that is
  not SQL, such as a DOM node, reports `unread-append`.
- An interpolation in another single-value position, such as one item of a
  longer select list or a `CASE WHEN` condition, is read as a value.
- A statement split across `.append()` whose pieces cannot be joined, such as
  one with `sql.raw(table)` as its table name, reports `unparsed-template`
  rather than `dynamic-relation`.

Key options: `--sql-tag`, `--sql-identifier-helper MODULE#NAME:INDEX` (Node and project `sqlIdentifierHelpers`), `--sql-constant`, `--import-specifier`, `--executor-name`,
`--extra-executor-name`, `--exclude-executor-name`, `--executor-factory-name`,
`--executor-type-name`, `--relation`, `--root`, `--format` and `--json`.
`--format human` prints `file:line access relation`; `--format paths` prints the
files that have a row. Omitted `--format` is human when stdout is a terminal and
JSON otherwise.

Node API: `sqlRelations({ files, sqlTags, sqlIdentifierHelpers, sqlConstants, importSpecifier, executorNames,
extraExecutorNames, excludeExecutorNames, executorFactoryNames,
executorTypeNames, relations, root })`, or a `{ type: "sqlRelations", files,
sqlTags, sqlIdentifierHelpers, sqlConstants, importSpecifier, ... }` report in `analyzeProject()`.
