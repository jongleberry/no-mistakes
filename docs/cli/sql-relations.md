# `no-mistakes sql-relations`

Code often builds SQL in one place and runs it in another: a helper returns a
join, a condition or a whole statement, and the file that writes it never calls
an executor. A rule about which code may name which table has to read those
templates too. This query returns the relations named by every trusted SQL
template in the given files, so a tool can decide which of them are allowed.

A tag is trusted only as configured, because a local function named `sql` says
nothing about SQL. When configured, named executors can also be opted into to
read plain-string and untagged-template SQL they execute. Whatever cannot be
read is reported with its file and line: a caller can ignore an extra row but
cannot notice a missing one. A skipped source keeps the `unreadable-file`
reason and includes the filesystem setting in `message`. Automatic skips also
produce a warning. Files listed in `skipFiles` stay quiet.

An explicit file and export name can also select a constant that holds a
quoted string or untagged template. A write in that row describes the SQL
at its declaration, even if no code executes it. Executor rows describe the
SQL supplied at a call. Selecting a declaration does not resolve imports at
the call site. A missing export fails the request and identifies the file
and name. Existing exports such as re-exports, aliases of other values and
call results are ignored.

A trusted builder can append a runtime table name. For example,
`` sql`delete from `.append(settings.storage.bucket) `` records a write through
`settings.storage.bucket` in `dynamicRelations`. A select from the same
expression records a read. This lets callers inventory access without
guessing the table name. The append stays unresolved. A value in a WHERE
condition or a fragment of unknown role gives no such evidence.

A configured identifier helper can preserve a member path through a call
and an immutable alias of its result. For example, appending
`pick(settings.table)` after `UPDATE` identifies a write through
`settings.table` when the imported `pick` preserves argument zero. A local
function with the same name supplies no such evidence. An alias of the
builder can hide earlier changes to the statement, so a named builder must
receive the append directly. The runtime table name remains unresolved.

If automatic configuration fails to load, the query keeps available rows
and reports `config-error` in `unresolved` because helper-based rows may
be missing.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/sql-relations.md)
