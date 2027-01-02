# Configuration

Repository settings define the scope of analysis and the policies that govern findings.

PostgreSQL checks can use migration SQL alone. A saved catalog or live
database can supply facts the migrations leave unknown.

### Identifier helpers

The optional `sqlIdentifierHelpers` list identifies imports that preserve a
runtime table name. The [relation query](../cli/sql-relations.md) can then
report the source of a read or write while keeping unknown SQL visible.

### Runtime-generated PostgreSQL tables

A migration may define a parent table while the application creates monthly
partitions. With `postgresCatalog.runtimeTables`, a reference such as
`public.events_202601` can use the replayed columns of `public.events`.
For example, `postgres-required-predicates` can tell which table owns an
unqualified tenant column in a join. The generated table has its own identity.
Its indexes and partition keys still require independent evidence.

An unmatched name such as `public.events_archive` follows the rule's existing
`unanalyzable` policy. See the [declaration example](../../plugins/no-mistakes/skills/no-mistakes/references/postgres-source.md#runtime-generated-tables).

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

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/README.md)
