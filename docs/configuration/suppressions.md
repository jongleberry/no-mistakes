# Suppression hygiene

When a finding disappears or moves, a suppression can conceal a future
regression. The check identifies comments that hid nothing and points to
their file and line. It distinguishes unused directives from invalid ones,
such as references to unknown rules. An incomplete analysis cannot establish
that a suppression was unnecessary.

## Allow-entry hygiene

An exception that no longer matches a finding can produce an
`unused-allow-entry` diagnostic at the configuration site. The check
requires evidence that the relevant scope was fully analyzed. A missing
literal path is a separate case. The path must be absent from both the
inventory and disk within the application's scope. An empty glob or a
narrowed run alone cannot establish that an entry is stale.

### Coverage boundaries

| Rule | Option | Complete-scope requirement |
| --- | --- | --- |
| `no-empty-or-comments-only-files` | `intentionallyEmpty` | The exact selected file was read successfully with a supported extension. Only empty or comment-only content uses the exception; existing excluded, unreadable, or unsupported files cannot prove staleness; absent literal paths use the missing-file proof above. |
| `postgres-required-comments` | `exemptColumnNamePatterns` | Column checks are enabled and the applicable catalog is complete. Only otherwise reportable missing or short comments use each overlapping pattern. |
| `postgres-column-naming` | `ignoreTablePatterns` | The applicable catalog is complete. Only otherwise reportable column-policy findings use each overlapping table pattern. |
| `postgres-finite-text-columns` | `ignoreTablePatterns` | The applicable catalog is complete. Only otherwise reportable finite-text findings use each overlapping table pattern. |
| `postgres-object-naming` | `plural.ignorePatterns` | Plural checks are enabled and the applicable catalog is complete. Only otherwise reportable pluralization findings use each overlapping pattern. |
| `postgres-sql-shape-policy` | `shapeOptions.keysetOnlySweep.ignoreTables` | The configured SQL and embedded-executor domain is fully checked. Only otherwise reportable full-table sweeps use matching selectors; partial, failed, or unrecoverable analysis cannot prove staleness. |

Several other exception lists already have their own stale diagnostics:
`postgres-no-add-column.allowedMigrations`,
`postgres-fk-index.allowedColumns` and `allowedTables`,
`postgres-redundant-index.allowedIndexes`,
`postgres-required-predicates.partitionKeyExemptions`, and
`postgres-column-naming.foreignKeys.requireForeignKey.exempt`. These retain
their rule IDs, messages, locations, severity, and existing matching semantics;
they do not also emit `unused-allow-entry` for checked files. Missing literal
`allowedMigrations.path` selectors use the shared hygiene policy. Workflow topology's
`unlockedWorkflowReasons` likewise has its own stale-reason check.

Policy vocabularies are deliberately outside this audit. This includes
`strict-package-layout.allowedRootFiles` and `allowedSubdirs`,
`production-dependency-declarations.allowedFields`,
`github-actions-composite-step-schema.allowedKeys`, PostgreSQL accepted column
or array element types, `postgres-explicit-columns.allowWholeRowFunctions`,
`postgres-object-naming.doubleUnderscore.allowPattern`,
`postgres-sql-shape-policy.shapeOptions.literalLimit.allowedValues`, and
`workflow-topology-policy.secretInventory.builtInExemptions`. They define
valid layouts, fields, types, function forms, values, or platform-provided
secret names, rather than individual finding exceptions. Secret inventory's
`reportUnused` audits declared repository and environment secrets under its
own contract; it does not audit built-in exemptions. Boolean policy switches,
root/file exclusions, and include filters also remain outside allow-entry
accounting.

`postgres-grouping-not-aggregation` supports the standard file, line, and next-line
directives in raw SQL and embedded source. Its five shape codes appear in advisory
`target` fields for consumer filtering, not as additional disable-comment rule IDs.
Retain a grouping optimization with a location-scoped directive and measured
explain-analyze and benchmark evidence; see the [rule examples](../rules/postgres-grouping-not-aggregation.md).
