# Configuration

Repository configuration defines the analysis boundary, the relationships
that count as evidence and the checks that can fail a run. Split configurations
and single files produce the same effective settings after discovery.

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

## PostgreSQL catalog supplements

The root `postgresCatalog` block controls optional database and saved-catalog
supplements for schema checks.

`sqlInclude` declares the shared migration scope when no project PostgreSQL scope
is selected. `schema` selects
the live database schema, defaulting to `public`. To supply a connection, pass
`check --connection-env <NAME>`. [Project PostgreSQL scope](projects.md#postgresql-scope)

`conflicts` accepts `warn` (default) or `error`. `conflictTreatment` accepts
`sql` (default), `skip`, `both`, or `database`. Explicit CLI or Node
invocation options override these configured values. PostgreSQL shape and naming
rules continue to use proven migration facts under each treatment when a
migration scope is configured. [Treatment behavior](../postgres-facts/generated-schema-catalogs.md#optional-schema-supplements)

Each `allow` entry identifies one conflicting object using the existing
[PostgreSQL object-ref syntax](../postgres-facts/schema-catalog-model.md) and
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

[Configure SQL declarations](../../plugins/no-mistakes/skills/no-mistakes/references/postgres-source.md#declare-schema-objects-created-outside-migrations).

### Runtime-generated tables

Each `pattern` is a Rust regular expression matched against the entire normalized
SQL relation name. Unquoted identifiers fold to lowercase. A qualified pattern
such as the example matches qualified references. The `template` is a
PostgreSQL table name, which can name a partition parent.

A reference resolves through the template when it matches exactly one
declaration and has no physical relation in the schema. Conflict treatment can
exclude a relation or leave a template without a complete column inventory.
References that cannot be resolved follow the rule's `unanalyzable` policy,
which defaults to `report` (equivalent to `unanalyzableSql: fail`); `advise`
and `ignore` are non-failing options.

`postgres-explicit-columns` uses the declared column count.
`postgres-no-transformed-uuid-predicates` uses declared column types.
Missing runtime index evidence follows `unanalyzableSql`. Checks for indexes,
constraints, triggers, or database state require evidence for the generated table.

## Configuration diagnostics

A valid glob that matches no files and a missing configured path are rule
findings, with the line of each offending entry; see
[`no-mistakes-config`](../rules/no-mistakes-config.md).

Values supplied programmatically or derived without an authoritative source
position use line 1 rather than an inferred line.

## Topics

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
- [Infrastructure (Terraform/OpenTofu)](infra.md)
- [Baseline ratchet](baseline-ratchet.md)
- [Suppressions](suppressions.md)
- [Integration route coverage](integration-route-coverage.md)
