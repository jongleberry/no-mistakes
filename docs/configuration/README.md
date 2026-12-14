# Configuration

Repository settings define the scope of analysis and the policies that govern findings.

PostgreSQL checks can use migration SQL alone. A saved catalog or live
database can supply facts the migrations leave unknown.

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
- [Infrastructure (Terraform/OpenTofu)](infra.md)

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/README.md)
