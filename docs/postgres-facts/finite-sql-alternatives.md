<!-- cspell:ignore functiondef viewdef constraintdef triggerdef -->

### Finite SQL alternatives

An executor call remains one `EmbeddedSqlCall`. Its `variants` contains the
complete SQL statements that can run when every alternative is recoverable.
`MAX_EMBEDDED_SQL_VARIANTS` is a hard limit of **16 versions per call**. Recovery
happens inside the existing TypeScript extractor pass; rules consume the
request's prepared statement facts for each version.

Supported alternatives include:

- conditional, `||`, and `??` executor arguments with recoverable outcomes;
- an untagged `${...}` ternary, `&&`, `||`, or `??` whose every reached branch is a literal or a same-file immutable `const` of those literals, including nested ternaries and logical expressions; an unknown reached branch or a cap overflow publishes no alternative ([builder versions](builder-versions.md));
- a list declared, pushed to and joined inside one function ([local lists](#local-lists));
- `.append(...)` and `+=` in straight-line `if` / `else` and `switch` bodies,
  including the path that does not append and supported switch fallthrough;
- `let` bindings assigned static SQL on different branches;
- code after `if (...) return` or `if (...) throw`, which runs only when the
  branch was not taken; a branch that can also `break` or `continue` is unread;
- direct same-file helpers that append static SQL to an imported `SQLStatement`
  typed parameter and return it, with a trusted tagged or complete local builder;
- nested trusted `sql` fragments, including conditional fragments and
  `condition && sql` fragments, whose absent path contributes no SQL.

For example, both executed statements are checked here. The second version
has no predicate even though the first does:

```ts
query(filtered ? "SELECT id FROM accounts WHERE id = $1" : "SELECT id FROM accounts");
```

Branch choices stay correlated across bindings assigned by the same branch;
later truthy or falsy guards on those values reuse the same paths. Recovery
does not invent combinations of mutually exclusive paths. `const` aliases of
known immutable bindings retain this correlation, including `!` and `!!`
aliases. Copies from mutable or unknown sources have independent snapshots;
they do not follow later source reassignments. Equivalent binary
arms with the same recovered SQL and physical origins count once toward the
version limit. SQL bindings unchanged across switch alternatives retain their
original choices, so unrelated cases do not create extra versions. Nested
fragments contribute their own SQL text and generated
placeholders are renumbered in composition order. Ordinary value interpolations
remain binds.

Some repeated tests in one function share a single decision, so SQL that needs
one of them to both pass and fail is not recovered. This covers truth tests and
`null` or `undefined` comparisons of a parameter the function never writes,
destructured or not, or of a plain `const`. Each other test is decided on its
own: a destructured `const`, a `let`, a property, a call, a written parameter,
and every test inside `with`.
Recovery can then list more alternatives than can run, which keeps a lock or a
finding rather than dropping one.

At maximum effort, repeated strict string equality/inequality tests on a stable
closed string-union parameter share one finite choice. This also applies to a
stable parameter member such as `options.mode` and a local immutable read alias
such as `const mode = options.mode`. Negation and short-circuit `&&` / `||`
tests preserve the same choices. The proof is limited to supported reads whose
member and receiver remain stable; a type annotation alone does not prove an
arbitrary object's runtime behavior. A written member, a receiver that escapes
before the guards, or an open `string` member cannot establish this correlation.
Receiver methods and member-valued tags can mutate the receiver, so they also
prevent this proof. Escapes in parameter initializers count before the body starts.
Direct member reads after `await` or `yield` stay conservative because the caller
can mutate the receiver while execution is suspended. An immutable alias captured
before suspension retains its finite value. Namespace type bindings take
precedence over enclosing aliases. Merged bindings and bindings that other files
can extend stay conservative when their owner cannot be established.

Independent conditions remain independent even when read from the same receiver.
For example, with
`options: { mode: 'widgets' | 'gadgets' | 'all'; after?: string }`, mode guards
can choose one selection or both with `UNION ALL`, while an
`if (options.after)` append retains both tail outcomes for each mode: three mode
choices times two tail outcomes. A mixed test such as
`options.mode === 'widgets' && options.after` must retain that independent truthy
or falsy choice within the feasible mode paths. An unknown condition does not
justify dropping its append or inventing incompatible mode combinations. An
invalid SQL tail remains subject to checking on every reachable alternative;
finite mode recovery does not validate that tail. This does not close the value
set of `options.after`, and the existing 16-version cap is unchanged.

Object and array destructuring assignments discard the earlier SQL snapshot
of every identifier they write, including nested, renamed, computed, rest and
default targets and TypeScript target wrappers. Subsequent calls remain
`Dynamic` until a fresh recoverable assignment supplies SQL. Member targets
write properties without discarding their receiver's binding; unrelated
bindings and aliases holding the old value retain their facts. Queries in
right-hand expressions, computed keys and defaults use the state at their
evaluation point, before the corresponding target is overwritten.

#### Counted parameters

Code that collects its values in an array often writes the parameter number with
the same expression: `` `name = $${values.push(name)}` ``. In an untagged
template the hole is one bound value when the expression can only be a whole
number: `push` or `length` of an array, sums of those with whole numbers, or a
`const` holding one. The array must be declared as an array literal or typed as
an array, because another type can have a `push` that returns text.

The number itself is not known, so no rule treats two such parameters, or such a
parameter and an authored `$1`, as the same value. A `number` parameter, a
counter that is incremented, and `$${...}` inside a quoted string or a name stay
unread: a caller can pass a fraction, and `'$1'` is text.

#### Local lists

```ts
const filters = ["deleted_at IS NULL"];
if (name) filters.push(`name = $${values.push(name)}`);
query(`SELECT id FROM accounts WHERE ${filters.join(" AND ")}`, values);
```

A `const` array literal that its own function only pushes to and joins is read
like a builder with `.append(...)`: each condition gives a version with and one
without its item. Each item must itself be readable, and every join uses the
same literal separator.

A test of the list's length, such as `if (filters.length === 0) return` or
`` filters.length ? `WHERE ${filters.join(" AND ")}` : "" ``, picks the versions
that have items. `"WHERE " + filters.join(" AND ")` reads the same as the
template. A `+` needs an operand that is surely text, because two numbers are
added up instead. An assertion function does not: nothing shows that it throws.

A list that can still be empty at the join, or that has more versions than the
limit, keeps the versions that are known, and the call is reported as incomplete.
Rules that judge each version on its own still report a violation in a known one.

The list stays unread when anything else can see or change it: a push in a loop
or a callback, a spread, an alias, another function, any other method, or a
write to `length`. An item that can be the empty string also leaves it unread. A list at
module level is not read this way, because any function of the module can push
to it.

Continue with [builder versions and conservative recovery](builder-versions.md).

[PostgreSQL fact sources](../postgres-facts.md)
