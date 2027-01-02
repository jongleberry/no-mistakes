<!-- cspell:ignore functiondef viewdef constraintdef triggerdef -->

## Embedded-SQL facts

`extract_embedded_sql_from_source` / `extract_embedded_sql_from_program` walk
an oxc TypeScript AST and resolve the SQL string executed at each database
call site.

Supported argument shapes:

- string literals
- tagged templates. A tag is trusted only when its binding is configured:
  a default import from `sql-template-strings` under any local name, a named
  import of `sql` from that module whose local name is still `sql`, or a
  `trustedSqlTags`
  named import or explicitly listed member such as `sql.unsafe` (including a rename) from that module or a subpath of it. An
  identifier spelled `sql` is not enough. A local helper, an import from a
  package that is not configured, and a parameter that shadows the configured binding
  stay unknown: the template is unanalyzable and the call remains a candidate.
  Other `sql`-named imports, including `import * as sql`, a default import
  from the configured module, and the same name from another module, remain
  untrusted. `trustedSqlTags` defaults to empty.
  `String.raw` with no interpolations is trusted only when `String` is the
  intrinsic, not a local import, class, parameter, or callable rebinding.
- template literals
- identifiers bound in scope (`const q = \`SELECT ...\`; query(q)`)
- named imports of immutable SQL strings passed directly to the executor.
  A local shadow, a missing export, and a shared mutable statement keep the
  call unresolved.

A helper can select a statement with a literal key test such as `'id' in row`.
When the parameter is unknown, the check follows both branches. In a
`sql-template-strings` bind, a projection such as `rows.map(row => row.id ?? null)`
takes one parameter regardless of list length. A callback that can append to
the statement still needs a separate proof.

When a helper directly returns a fresh `sql-template-strings` statement,
the reader can follow a call with `new Date(...)`, an object with an arithmetic
or template field, or a value with `?? null`. It must prove that every
interpolation binds one value. For a zero-argument
factory, the reader can also follow conditional appends when it can account
for every suffix. A shared builder or unknown suffix stays unresolved.

A helper returning `{ text, values }` can pair each optional value with a
fixed filter. For example, after one initial value, two independent guards
that push a value and then a predicate using `values.length` give four
statements. Either predicate alone uses `$2`. Together they use `$2` and
`$3` in push order. The empty join contributes no predicate. This proof
requires fresh local arrays, a literal join separator and no other writes
or aliases. A runtime predicate stays unresolved.

With only `sql.unsafe` configured, a nested template tagged by
`sql.type(schema)` can splice SQL into the outer statement. The extractor
follows factory calls back to the imported export, including through a rename
or namespace. The outer statement stays unresolved so each rule can apply
its unanalyzable policy. The factory gains no independent tag trust.

Value interpolations in a parameterized tag become `$N` binds, in the same
order as the driver parameters. Untagged interpolations and unresolved
identifier holes use `sql_placeholder_N` instead. Generated markers retain
their provenance when fragments are joined; authored `$N` and
`sql_placeholder_N` text is not renumbered.

A same-file `const` string, no-substitution template, or `as const` scalar is
spliced into that placeholder instead, including nested untagged templates up
to depth 8. A constant object-literal member is spliced only when the binding
is never referenced except as `X.member` reads, and is never exported or
written (including a write after the read). A poisoned member keeps the proved
SQL and substitutes `sql_placeholder_N` for that member. The same literal
exported from another file is spliced when it is interpolated into an untagged
template or passed to `.append`, including `as const`. A default export of a
string or a no-substitution template is that literal, including one wrapped in
parentheses or a type assertion. `export default QUERY` follows the const it
names. A static namespace read such as `ns.CONST`, without optional chaining,
follows that export through the same prepared module resolver, including named
re-exports and star barrels. The namespace must be a runtime import with no
local shadow; methods, computed or nested members, type-only imports, unresolved
modules, and non-const exports stay unknown.

A tagged builder is mutable even when its binding is constant. Namespace
and default imports of builders stay unknown. A named `export const`
initialized with a substitution-free `sql-template-strings` literal can supply a
static fragment in `` sql`SELECT id FROM items`.append(lockClause) `` when the
exporter never reads the object and every importer only appends it to fresh
statements. An alias that exposes the object, a mutation in another module,
a barrel or a namespace import prevents this proof. Primitive strings still
recover. `let`, reassigned bindings, computed
initializers, spreads, computed keys or writes, nested members, numeric keys,
getters, and methods stay unknown. `no-object-mutation` (#2219) keeps object
members in this shape.

A placeholder stands for a parameterized value. When a trusted tag's
interpolation instead splices another SQL fragment, the fragment's SQL is
inlined into each recoverable alternative; it is never treated as a bind value.
A fragment is a nested trusted tagged
template, a call on the trusted tag (`sql(...)`, `sql.raw(...)`,
`sql.join(...)`), a member call on a fragment (`.append(...)` on a nested template), a
conditional, logical, sequence, or array expression that can yield one, or an
identifier whose lexical binding is initialized or assigned a fragment. A
plain value with the same name in another scope remains a bind. Rules with
`unanalyzableSql: fail` report calls whose complete alternatives cannot be
recovered instead of reading the fragment as a bind value. In an executed
call's text, an unresolved
fragment splice, including `.append` of an unknown fragment, is not published
as `sql_placeholder_N`. Public dynamic facts stop at the verified statement
prefix before that fragment; text after it is not joined across the missing SQL.
The complete pending template retains the suffix for successful later recovery.
A fragment before any known statement publishes no SQL prefix.
A standalone builder fragment fact is different: nothing later fills its copy
of the marker, so each unresolved hole is published as `sql_placeholder_N` and
the suffix stays around it, marking where the missing SQL belongs. The one
exception is a returned value with nothing readable before its first hole:
whitespace and comments do not prove the value was SQL, so its text is not
recoverable at all, while readable markup before the hole proves it was never
SQL and stays unreported.
An unresolved identifier interpolation, including a
frozen-record field, stays `sql_placeholder_N` until its alternatives are
known. Every value interpolation in a parameterized tag is a `$N` bind,
including numeric and string constants and arguments to a table-valued
function after `FROM`. One sequence covers the entire statement, including
appended local and imported helper fragments. Identifier holes and raw SQL
fragments do not consume value-bind numbers. Identifier placeholders retain the
tail after them; resolved fragments restore the complete pending template. A resolved string constant, including a template that
builds one, stays that bind when the hole is a value. It is not copied into
the statement as text. An imported number or other non-SQL value, including
one referenced from a helper that is appended later, stays a bind too. It does
not leave the statement dynamic, and it does not drop the SQL around it. A
nested tagged template, a declared SQL fragment, or an identifier taken from a
closed record still splices. A `$` written
immediately before a numeric or unknown hole is a positional parameter, with
the hole's own digits when it is a numeric literal and the hole index
otherwise, and with no separator. An untagged template can count its parameters
at run time; see [counted parameters](finite-sql-alternatives.md#counted-parameters).
A separator is inserted only between two
adjacent value holes of a tagged template. An adjacent empty fragment, or one
that starts with its own punctuation, is spliced unchanged. Scalar values in
`SELECT` projections and `CASE` arms remain binds, including imported constants
and empty or punctuation-leading strings; their text never becomes SQL syntax.

For example, `SQL` followed by the template
`` `SELECT ${id} FROM generate_series(1, ${HARD_MAX}) LIMIT ${HARD_MAX}` ``
recovers `SELECT $1 FROM generate_series(1, $2) LIMIT $3`, even when
`HARD_MAX` is imported. A reconstructed statement keeps exact rule evidence;
generated bind markers alone do not create an opaque SQL tail. A genuinely
unresolved SQL fragment still retains uncertainty.

Numeric literal alternatives inside untagged template holes are stringified using
JavaScript number formatting, including radix and exponent literals. For example,
`$${lower ? 4 : 3}` recovers `$4` and `$3`, just like string literal alternatives.
Numeric zero retains its falsy value while evaluating logical alternatives;
coercion to SQL text happens at the template boundary. Parameterized SQL tags
continue to bind interpolated values instead of splicing numeric text. Unknown
alternatives and arithmetic that cannot be proved still retain uncertainty.

### Scalar record members in parameterized tags

A parameterized tag keeps fields of an imported helper's fresh scalar record as
value binds, including fields selected by scalar ternaries. A speculative frozen
record lookup must not make those values opaque. The prepared helper program must
prove one direct object-literal return with unique own data fields, scalar inputs,
and no calls, spreads, accessors, prototype changes, or nested containers. Ordinary
string templates and relation holes retain their existing identifier requirements.
Frozen records behind validated keys still supply correlated SQL identifiers.

[PostgreSQL fact sources](../postgres-facts.md)
