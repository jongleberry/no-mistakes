# PostgreSQL regression SQL

Schema checks distinguish analyzed statements, recognized unsupported PostgreSQL
syntax, and malformed or unknown SQL. Complete recognized unsupported statements
normally produce advisories under the default policy. The complete VACUUM and
SET forms described below recover quietly. Explicit `options.unanalyzable`
(`report`, `advise`, or `ignore`) retains its configured meaning. A command prefix
or balanced parentheses alone do not prove a statement valid.

The PostgreSQL 17 regression witnesses include utility commands such as VACUUM,
REINDEX, CLUSTER, cursor movement, prepared transactions, transaction settings,
COPY, EXPLAIN, privileges, and constraint comments. Recognition validates the
complete command, including required names, clauses, and argument lists. These
utility statements do not invent schema facts. Malformed near misses remain
findings under the default policy.

Statement analysis accepts PostgreSQL 18 generated expressions with explicit
`VIRTUAL` or `STORED` storage and with the default storage omitted. Complete
`VACUUM` commands and session settings such as `SET CONSTRAINTS` and
`SET XML OPTION` can pass without an AST when the parser lacks their grammar.
Recognized `DO` blocks retain the SQL facts recovered from their bodies.

Schema SQL and standalone DML SQL that are not valid UTF-8 are decoded lossily
and analyzed, so a stray byte does not replace the file with a line-1 encoding
diagnostic, and other selected files still contribute schema facts, statement
facts, and policy findings. An unreadable selected file fails the rule and
names that file. Only the prepared pass is per-file.

A CREATE RULE action list can contain semicolons. The list remains part of that
rule's statement, so a later action is not reported as an orphan statement.
Unsupported rule grammar still receives its own diagnostic. Ordinary malformed
parentheses do not prevent recovery of subsequent migration statements.

Saved witnesses come from PostgreSQL `REL_17_STABLE` revision
`bd807012669ed8573317562b78c1221e4fabe373`, `src/test/regress/sql`.
The acceptance boundary is syntax, so a statement can be recognized even when
PostgreSQL later rejects its table, role, option value, or other semantic state.
The fixtures also retain malformed grammar controls.

In a view, quantified `VALUES` comparisons with `=`, `<>`, `<`, `<=`, `>` or `>=`
are parsed and analyzed. For example, `CREATE VIEW flags AS SELECT 1 = ANY
(VALUES (1), (2)) AS found` records a write to `flags`, even when a row
itself contains another quantified comparison.

Full regression statements with index opclass parameters, XML table columns, `TABLESAMPLE` with a null repeatable seed,
recursive CTE `SEARCH`, and a whole-row cast in a CTE-backed `MERGE` receive
the same syntax-based recognition. Recognition validates the original clauses
before checking a parser copy; malformed variants remain findings.

PostgreSQL array slices have lower and upper bounds, without a stride. Targets
such as `a[1:2:3]` remain findings; use a valid slice such as `a[1:2]`, an
individual index such as `a[1]`, or `a[:]` for the full slice.

Column `STORAGE` and `COMPRESSION` modifiers can be combined with a table access
method, for example `CREATE TABLE k (a int STORAGE plain) USING heap`. Complete a
`USING` clause with its method, or omit that clause. A range partition key must
name an expression, for example `PARTITION BY RANGE (a)`, rather than `RANGE ()`.
