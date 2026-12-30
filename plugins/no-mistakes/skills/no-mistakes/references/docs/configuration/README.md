# Configuration

`no-mistakes` uses `.no-mistakes.yaml`, `.no-mistakes.yml`,
`.no-mistakes.json`, or `.no-mistakes.jsonc`.

For automatic discovery, a repository can also split sections into a
`.no-mistakes/` directory. Each direct child names a top-level section, such as
`.no-mistakes/rules/` or `.no-mistakes/tests/`; files below that directory
contain fragments of that section without repeating its outer key. For
example, a file in `.no-mistakes/rules/` contains a list of rule entries. Any
subdirectories below a section are organizational only. Fragment files accept
the same `.yaml`, `.yml`, `.json`, and `.jsonc` extensions as the root config.

The optional root config is merged first, followed by fragment files in sorted
relative-path order; each file's original list order is retained. Mappings
deep-merge and lists concatenate. Top-level scalar settings stay in the root
file because they have no section directory. Repeating a scalar key or merging
incompatible value types is an error that identifies the source files; values
are never silently overwritten. Duplicate named entries in a list section
across fragment files are errors that identify both files. Existing duplicate
validation for a single config file remains in force. Unknown section names,
unrecognized file extensions (except dotfiles and Markdown files), and config
files placed directly in `.no-mistakes/` are errors. Paths inside fragments,
including project roots and test paths, remain relative to the repository root.
An explicit `--config <file>` loads exactly that file and does not load
`.no-mistakes/` fragments.

When splitting an existing config, keep top-level scalar values inline and move
section contents into matching fragment directories. See the
[split-config migration guide](../migrations/split-no-mistakes-config.md) for
how to update code that reads the config and CI path filters.

```yaml
projects:
  web:
    type: nextjs
    root: web
tests:
  playwright:
    configs: web/playwright.config.ts
queues:
  factories: [createQueue]
effects:
  valkey:
    categories:
      cache: [ValkeyCache, getEntityCache]
      pubsub: [createPublisher]
effort: max
unanalyzable: report
reportUnusedDisableDirectives: advise
reportUnusedAllowEntries: advise
rules:
  - rule: unique-exports
    projects: [web]
```

The `effects` map declares named effect families for the
[`effects`](../cli/effects.md) query (`effects <kind> --entry <file>`); each
`<kind>` maps category labels to the function/constructor names that belong to
them.

`effort` sets the repository default and defaults to `max`. Every rule accepts
`options.effort: low` or `options.effort: max`. Null and the empty string act
like an omitted option. Other values are configuration errors, including on
disabled rules. A rule's option overrides the repository value, and a check
invocation's `effort` overrides both. Single-mode rules run their sole analysis
at either setting. The check report warns when `low` was requested and the
rule runs at `max`.

Set [`baselineRatchet`](baseline-ratchet.md) to the repository-relative path
of a committed check baseline to fail on new SQL analysis gaps and advisory
findings. For PostgreSQL gaps delegated to the baseline, a new gap fails and
an existing allowance passes regardless of the per-rule SQL gap policy. Use
the [baseline exemption directive](baseline-ratchet.md) for an intentional gap.

`unanalyzable` sets the repository policy for inputs a
rule cannot analyze (`report`, `advise`, `ignore`, or `error`); a rule's
`options.unanalyzable` overrides it. Any explicit `unanalyzable` or
`unanalyzableSql` value, on the repository or on a rule, replaces the schema
default with that policy. The explicit `report` in this example therefore makes
unanalyzable PostgreSQL body statements fail, and it turns complete
recognized-unsupported top-level forms into findings. An explicit `advise`
still advises those statements, and `ignore` omits them. Omitting both keys
preserves the schema defaults:
those body statements and recognized-unsupported forms advise, while malformed
or unrecognized top-level statements still fail. The top-level and per-rule
`unanalyzableSql` keys are aliases; legacy PostgreSQL rule parsers may retain
their `fail` spelling, which maps to the shared `report` policy. The shared
`report` value is translated to each legacy parser's expected spelling. At a
repository scope, and for rule applications that consume the shared policy,
canonical `unanalyzable` takes precedence when both keys are set. The alias is
still validated in those cases, so an invalid value remains a configuration
error even when the canonical value is valid. Legacy PostgreSQL applications
that historically ignored this per-rule payload continue to ignore it for
compatibility.
[`postgres-lock-inventory`](../../rules/postgres-lock-inventory.md#options-and-defaults) uses a
single analysis mode and by default (`baselineUnanalyzed: false`) reports every
incomplete SQL input; when `baselineUnanalyzed: true` is configured, it keys
unresolved allowances by a stable fingerprint plus duplicate ordinal and
reports unresolved growth and unused allowances (`stale-baseline`). Legacy
line-keyed and per-file entries remain readable until rewritten. A failed
whole-file scan also produces a finding and blocks baseline writes. Omit
per-rule `unanalyzable` and `unanalyzableSql` for this rule.
When a low-effort rule requires a partner check that is missing or outside its
configured scope, `check` warns and runs that rule at `max`.
For example, [`github-actions-job-timeouts`](../../rules/github-actions-job-timeouts.md#effort)
uses a covering `github-actions-step-timeouts` partner to avoid redundant
step comparisons when the partner caps steps below the job deadline.

`reportUnusedDisableDirectives` defaults to `advise`: stale disable comments and
comments naming unknown or disabled check rules produce non-failing advice.
Use `report` to fail the check. The `ignore` mode keeps unknown rule IDs
visible as advice and omits other suppression diagnostics. See
[suppression hygiene](suppressions.md) for locations, examples, and API parity.

`reportUnusedAllowEntries` independently controls proven stale configured
exceptions: `advise` (default) returns `unused-allow-entry` advice, `report`
fails the check, and `ignore` omits those diagnostics. Individual rule
applications may override it with their own `reportUnusedAllowEntries` field.
Incomplete selector coverage never establishes staleness, but a literal file
path within the configured scope is also stale when absent from both the visible
inventory and disk. See [allow-entry hygiene](suppressions.md#allow-entry-hygiene).

The top-level `frontendRoot`, `assertNoFetch`, and `reactTraits` fields are
legacy compatibility settings for the standalone `react` command. Prefer
project-scoped roots and `tests.playwright` settings for new configurations;
the legacy fields do not change shared frontend-app resolution.

## PostgreSQL schema replay

For PostgreSQL schema rules that use migration replay, `report` (the default)
and `advise` retain the warnings for skipped rules or partial evidence.
`ignore` also skips unresolved checks and retains coverage warnings.
`error` adds a rule finding when an opaque DDL statement still leaves a
category of evidence required by the rule unresolved. The finding points to
the statement and supports the usual SQL disable directives. A query rule
that selects no query files emits no replay gap finding for those queries.
When a rule selects a query file, its migration evidence can still come from
outside the query include patterns. Coverage warnings remain visible.

These checks audit the schema even when no query file is selected.

- `postgres-no-generated-column-writes` checks configured `extraGeneratedColumns`
  and `triggerMaintainedColumns`.
- `postgres-required-predicates` checks partition keys with `partitionKeys: require`.
- `postgres-json-relation-ids` checks fingerprints with `fingerprintNamePattern`.

A saved catalog or live database can supply the missing evidence.
Ordering-coverage catalogs
resolve only the column and key metadata their rows prove; a rule that needs
comments or enum definitions keeps the gap, since ordering rows never carry
those facts. Rules that require evidence available only from PostgreSQL still
skip with a warning when that input is absent. Outside schema replay, `error`
follows the rule's `report` behavior.

Use the shared `unanalyzable` key at repository or rule level to select
`error`. Project-level `postgres.unanalyzableSql` and rule-specific legacy SQL
parsers retain their accepted spellings.

## PostgreSQL catalog supplements

The root `postgresCatalog` block controls optional database and saved-catalog
supplements for schema checks.

```yaml
postgresCatalog:
  sqlInclude: [db/migrations/**/*.sql]
  schema: public
  conflicts: warn
  conflictTreatment: sql
  allow:
    - object: column:public.accounts.id
      reason: The deployed column type is intentionally different during rollout.
```

`sqlInclude` declares the shared migration scope when no project PostgreSQL scope
is selected. `schema` selects
the live database schema, defaulting to `public`. To supply a connection, pass
`check --connection-env <NAME>`. Set `schemaCatalogPath` on the project
PostgreSQL scope or the rule to supply a saved catalog. [Project PostgreSQL scope](projects.md#postgresql-scope)

When the configured file is absent, a rule with matching migration files
uses those files alone and reports a warning. Remove `schemaCatalogPath` for
a migration-only configuration or regenerate the catalog to restore its evidence.

`conflicts` accepts `warn` (default) or `error`. `conflictTreatment` accepts
`sql` (default), `skip`, `both`, or `database`. Explicit CLI or Node
invocation options override these configured values. PostgreSQL shape and naming
rules continue to use proven migration facts under each treatment when a
migration scope is configured. [Treatment behavior](../postgres-facts/generated-schema-catalogs.md#optional-schema-supplements)

Each `allow` entry identifies one conflicting object using the existing
PostgreSQL object-ref syntax and
requires a nonempty `reason`. An allowed conflict remains in the report with
its reason. An allowance that no longer matches a conflict is reported as stale.
The treatment option controls evaluation of allowed conflicts and conflicts
permitted by `warn`. The report retains each conflict diagnostic.

### Schema objects created outside migrations

Migration replay uses selected SQL declarations to identify domains, enums,
functions, and comments created by application code. It also recovers supported
unconditional DDL in PL/pgSQL `DO` blocks. Unresolved column types produce
warnings and defer checks that need the type. Trigger-body counts require
resolved trigger functions. A catalog supplement can fill gaps in replay.

[Configure SQL declarations](../../postgres-source.md#declare-schema-objects-created-outside-migrations).

### Runtime-generated tables

Use `postgresCatalog.runtimeTables` when application SQL creates tables whose
columns follow a parent or template already defined in the selected migrations.

```yaml
postgresCatalog:
  sqlInclude: [db/migrations/**/*.sql]
  runtimeTables:
    - pattern: 'public\.events_[0-9]{6}'
      template: public.events
```

Each `pattern` is a Rust regular expression matched against the entire normalized
SQL relation name. Unquoted identifiers fold to lowercase. A qualified pattern
such as the example matches qualified references. The `template` is a
PostgreSQL table name, which can name a partition parent. Use a qualified
template when migrations define the same table name in several schemas.

A reference resolves through the template when it matches exactly one
declaration and has no physical relation in the schema. Conflict treatment can
exclude a relation or leave a template without a complete column inventory.
References that cannot be resolved follow the rule's `unanalyzable` policy,
which defaults to `report` (equivalent to `unanalyzableSql: fail`); `advise`
and `ignore` are non-failing options.
Declare only tables that share the template's columns.

`postgres-explicit-columns` uses the declared column count.
`postgres-required-predicates` uses column names and positions for explicit
`requireColumns` checks on the generated table, including aliases and joins.
`postgres-json-relation-ids` uses column positions to identify the destination
of positional inserts and match exceptions on the generated table.
`postgres-no-transformed-uuid-predicates` uses declared column types.
Missing runtime index evidence follows `unanalyzableSql`. Checks for indexes,
constraints, triggers, or database state require evidence for the generated table.

## Configuration diagnostics

Invalid-glob configuration errors and `no-mistakes-config` findings include
the selected configuration filename and source line when the parsed value has
an authoritative position. This works for `.yaml`, `.yml`, `.json`, and
`.jsonc` configuration files, including a custom filename selected with
`--config`. An invalid glob remains a fatal configuration error, now
attributed to its entry:

```yaml
# .no-mistakes.yml
rules:
  - rule: unique-exports
    scope: repository
    exclude: ["src/**", "[bad"]
```

The fatal diagnostic includes the source file, line, rule application, field,
and parser detail:

```text
.no-mistakes.yml:5: rules[0] (unique-exports).exclude[1]: contains invalid glob `[bad`: error parsing glob '[bad': unclosed character class; missing ']'
```

A valid glob that matches no files and a missing configured path are rule
findings, with the line of each offending entry; see
[`no-mistakes-config`](../../rules/no-mistakes-config.md).

Values supplied programmatically or derived without an authoritative source
position use line 1 rather than an inferred line.

## Topics

- [Suppression hygiene](suppressions.md)
- [Integration route coverage](integration-route-coverage.md)
- [Categorized changes](changes.md)
- [Check baseline ratchet](baseline-ratchet.md)
- [Discovery](discovery.md)
- [Splitting a config file](../migrations/split-no-mistakes-config.md)
- [Projects](projects.md)
- [Tests and selectors](tests.md)
- [Queues](queues.md)
- [Effects](effects.md)
- [Rules](rules.md)
- [Test plan](test-plan.md)
- [Filesystem](filesystem.md)
- [CI workflow analysis](ci.md)
- [Workflow secret inventory](workflow-topology-policy.md)
- [Workflow topology concurrency](workflow-topology-policy-concurrency.md)
- [Workflow activity type policy](workflow-topology-policy-activity-types.md)
- [Workflow forbidden events](workflow-topology-policy-forbidden-events.md)
- [Workflow secrets inherit policy](workflow-topology-policy-secrets-inherit.md)
- [Changed-file checks](checks.md)
- [Generated sources](generated-sources.md)
- [Infrastructure (Terraform/OpenTofu)](infra.md)

Configure opt-in [coverage producer assertion ownership](../../rules/coverage-producer-assertion-owner.md) through rule options: exact producer functions, binding-aware assertion imports, explicit ownership contracts, and traversal bounds.

The `postgres-lock-written-rows-only` rule accepts `executorOptionProperties`
(default `[]`) for explicit static transaction-routing options such as
`{ query: tx }`. See the [rule options](../../rules/postgres-lock-written-rows-only.md#resource-scoped-transactions-and-executor-options).
