<!-- Copied from docs/postgres-sql-verdicts.md by scripts/skill-references.cjs. Edit the source, then run `node scripts/skill-references.cjs --write`. -->

# PostgreSQL SQL verdicts

`no-mistakes check --include-sql-verdicts --format json` adds `sqlVerdicts` to
the check report. `check({ includeSqlVerdicts: true })` and a check report in
`analyzeProject()` expose the same array. The field is absent by default.

A module-private function can forward a complete SQL string through a
parameter or the field of a fresh record when every caller supplies the same
text. A single synchronous return can also pass the string to the executor.
The verdict belongs to the execution site. If callers disagree or the record
escapes, that evidence cannot establish the SQL.

Each row identifies a configured executor profile, rule application, enabled subcheck,
source file, half-open byte span of the call, and one status:

`application.index` is the zero-based ordinal among enabled applications of
that rule in configuration order; `application.name` appears when configured.
Two overlapping applications remain separate rows even when they inspect the
same call and reach different verdicts.

- `violation`: a policy violation is proven for at least one complete SQL
  alternative, or a verified prefix proves it independently of an opaque tail.
- `proven-clear`: every exhaustive alternative satisfies that subcheck, or a
  verified prefix settles a prefix-only obligation such as a leading annotation.
- `abstain`: missing SQL, incomplete alternatives, parse failure, or catalog
  uncertainty prevents either conclusion. A parse failure outside every
  conflict statement does not block a clear result for
  `postgres-conflict-ordering`: that failure cannot hide an `ON CONFLICT`.
  For `postgres-conflict-ordering`,
  `unresolved-arbiter`, `ambiguous-arbiter`, and `unresolved-source-order` are
  still failing check findings; their ledger row stays `abstain`
  (`unresolved-conflict-catalog-or-source`) because the catalog or source shape
  proves neither a violation nor a clear result. A `SELECT *` that cannot be
  expanded follows `unanalyzableSql` instead of failing as an ordinary
  violation, and likewise abstains with `unresolved-conflict-catalog-or-source`.
  A multi-row `ON CONFLICT DO NOTHING` with no conflict target is a `violation`
  on a verified prefix: a trailing interpolation cannot add that target. The
  row keeps `verified-prefix` evidence and `opaque-sql-tail` as residual
  uncertainty. An order finding still abstains, because the tail can supply
  the missing `ORDER BY`.

`evidence` is `exact`, `exhaustive-union`, `verified-prefix`, or
`policy-exemption` when a proof exists. A safe directive can prove the policy
exempt without claiming the underlying SQL is complete. `residualReasons`
names remaining uncertainty. `knownPrefix` and
`helperLines` appear when prepared analysis has that source evidence. A finite
`Possible` value with an implicit unknown alternative is not an exhaustive
union. Overflow beyond the bounded alternative cap abstains unless a subcheck
can prove its result for the omitted alternatives. For duplicate keyed lookups,
the union can cover all possible lookup pairs even when it does not enumerate
every combination of filters. Standalone
SQL-builder fragments are distinct from configured executor calls.

A named import of an exported `const` from a literal
`sql-template-strings` tag can contribute SQL through `.append()`. The
reader checks all consumers because the binding is constant but the object
can change. A fluent chain or consecutive appends to a fresh local builder
can copy the text. An alias that escapes, an unknown receiver, or a missing
module leaves the fragment unproven.

An opaque tail leaves the unfinished statement uncertain. The verdict records
the opaque tail and retains any findings that the known SQL proves. A
malformed statement terminated before the opaque tail still produces
`invalid-sql`.

The optional array is a raw proof inventory, including calls whose diagnostic
finding or advisory is suppressed. Suppression controls the `rules` and
`advisories` lists; it does not erase the call or alter its proof status.
An existing contextual finding can coexist with whole-call `abstain` when
another reachable invocation remains unknown; the row does not promote one
observed context into proof for every execution.

Each PostgreSQL rule application accepts `unanalyzable: advise` (or the
SQL-specific `unanalyzableSql: advise` alias) to place its
residual uncertainty in the non-failing `advisories` list. Each executor call,
rule, configured application, and executor profile produces at most one residual
advisory. Its `target` lists unresolved checks in sorted, comma-separated
order and may name more than one check. The advisory message writes each
residual reason as a plain sentence explaining what could not be read and what
to write instead, using the rule's own wording for unreadable or unparseable
SQL. It omits the repeated rule name, renders generated interpolation markers
(`sql_placeholder_N`) as `${…}` inside `known SQL prefix`, and includes helper
lines when present. Application numbers in advisory messages count from 1 and
appear only when a rule has more than one enabled entry in configuration
(a single named entry shows its name without a number). In contrast, the
optional `sqlVerdicts` JSON ledger keeps `application.index` zero-based,
`residualReasons` as raw codes, and `knownPrefix` with its original markers.
When any grouped obligation is a violation alongside unresolved SQL, the
message says it proved a violation, but remaining SQL is unresolved. Complete
policy advice and abstain-only groups state their sentence directly. A single
subcheck keeps its existing target. The optional ledger remains one row per
obligation.

Advice is attributed to the executor call's starting line, including multiline
finite alternatives and imported SQL. The original half-open call span remains
the aggregation identity, so separate calls on one line stay separate. Proven
findings retain their existing SQL branch/helper origin lines. Fail-mode parse
errors retain the invalid alternative's origin line as well. Suppress advice
at its executor call line; helper lines remain contextual evidence in its message.
This avoids moving existing failures when a call also has unresolved SQL.

Existing `fail` and `ignore` choices keep their behavior; query annotation's default name for `fail` is `report`.
Proven violations continue to fail even when the same call has residual
uncertainty. This includes decidable unannotated literal heads at annotation
`effort: low`: `advise` and `ignore` apply only to unknown heads. `no-mistakes` file and line suppression directives apply to
advisories as they do to findings.

Application identity borrows the request's prepared facts and report-local sink.
Creating another configured application does not copy the prepared file/TS
containers or recount unproven member queries. Concurrent applications retain
separate configured indices and names; separate check reports retain separate
sinks. Actual supplemental fact/catalog projections still compose their own
requested view. The disabled ledger returns before constructing an application
view or allocating its name.
