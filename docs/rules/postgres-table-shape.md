# `postgres-table-shape`

## Why and when

Teams settle on one shape per concept: `_revisions` tables store `changes jsonb`
and reject updates, work queues share lease columns, and vote tables are one
table per target. Without a check, the next table is built a different way.

## What it catches/requires

The rule reads tables, columns, foreign keys, primary keys, triggers, and enum
names replayed from configured migration SQL; a saved catalog or live connection can supply facts that replay leaves unknown. Every table and partitioned table is checked
against every shape whose `tablePattern` matches. Set `matchColumns` to apply
the shape only when all listed column names already exist. A table may match
several shapes.

With `reportWriteOnlyColumns` enabled, an unavailable migration view definition
produces a finding at the catalog path naming the view, including views outside
the rule's file scope. Write-only analysis needs those definitions to rule out
reads. The other table-shape checks still run.
These evidence findings keep their own text and name the missing views.
A matching saved catalog or live database can provide the unavailable
definition when its table and column reads agree with replay. A view that may
have survived a cascade remains a write-only evidence gap until a catalog
establishes its absence or supplies a compatible definition.
A view that reads only system relations outside the catalog projection
and makes no routine calls contributes no direct reads for same-named
application columns.

Use `commentReasonTokens` to require evidence in the catalog's table comment.
A matching table passes when its comment contains any configured token as a
case-sensitive, whitespace-delimited word. For example, `Owner: worker`
does not match the single token `owner:worker`, but `Batch owner:worker` does.
Use a reasoned `allow` entry for an intentional exception.

Here a table with both lease columns needs a comment such as
`COMMENT ON TABLE jobs IS 'owner:worker';`. A table with one lease column
is outside the first shape. A cursor table without a comment or matching
allow entry produces a finding.

A named required column must exist. Each mismatched property is its own
finding: type (case-insensitive), nullability, a sole-column foreign key,
`ON DELETE`, and `references`. If several sole-column foreign keys exist, any
one that satisfies the foreign-key properties passes; otherwise the finding
uses the first key in name order. `references` compares unqualified table
names, ASCII case-insensitively. No foreign key produces only the not-a-foreign-key
finding.

A `namePattern` column passes when at least one column matches the pattern and
every given property. The same column may also satisfy a named requirement.
If a name-matching column meets the known properties but its type is unresolved,
the rule defers the patterned requirement and warns about incomplete evidence.
For a named column, the rule still checks known properties while deferring
its type requirement.
`foreignKey: false` rejects a sole-column foreign key; omitting it does not.
`foreignKey: false` with `references` or `onDelete` is a configuration error.
A missing match names `nullable: true` as `nullable`.
`forbiddenColumns` are exact names. `requiredTriggers` use
`CatalogTrigger::matches`, with the same defaults as
`postgres-column-requires-trigger` (`before`, `[update]`, `forEachRow: true`).
A `WHEN` clause or an `UPDATE OF` column list does not satisfy a table-wide
update trigger. `forEachRow: true` with `truncate` is a configuration error.

When `primaryKeyTypes` is non-empty, a missing primary key or an empty column
list is reported. Otherwise each key column, in key order, must have a listed
`data_type`. The word `enum` matches a catalog enum after dropping the schema
from both names. The rule defers an unresolved key column's type requirement
with a warning and checks the other key columns. An empty list leaves keys
unchecked.
`references` splits quoted identifiers before dropping the schema.
A blank entry in `references` is a configuration error.
A blank `type` is a configuration error.
`bannedTablePatterns` apply whether or not a shape matches.
`include`, `exclude`, and `projects` filter the catalog path.
A non-empty rule `message` replaces the text of policy findings and keeps the catalog path and locator. Stale allow-entry diagnostics retain their specific text.

Findings use `table:<name>`. Shape texts start with `(shape <name>)`.

## Valid example

`order_revisions` has `id`, an `_id` foreign key, `revised_by_id` with
`ON DELETE SET NULL`, `changes jsonb NOT NULL`, and a
`BEFORE UPDATE OR DELETE` trigger executing `fn_reject_mutation()`. `orders`
matches no shape and no banned pattern. `article_votes` has `user_id uuid`
`NOT NULL` referencing `users` with `ON DELETE CASCADE`, plus `score smallint`
`NOT NULL`. `report_export_cursors` is keyed by the `report_types` enum.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "orders": {
      "columns": {
        "id": {
          "dataType": "uuid",
          "nullable": false
        }
      }
    },
    "order_revisions": {
      "columns": {
        "id": { "dataType": "uuid", "nullable": false },
        "order_id": { "dataType": "uuid", "nullable": false },
        "revised_by_id": { "dataType": "uuid", "nullable": true },
        "changes": { "dataType": "jsonb", "nullable": false }
      },
      "foreignKeys": {
        "order_revisions_order_id_fkey": {
          "columns": ["order_id"], "referencedTable": "orders",
          "referencedColumns": ["id"], "onDelete": "cascade"
        },
        "order_revisions_revised_by_id_fkey": {
          "columns": ["revised_by_id"], "referencedTable": "users",
          "referencedColumns": ["id"], "onDelete": "set null"
        }
      },
      "triggers": {
        "reject_revision_mutation": {
          "definition": "CREATE TRIGGER reject_revision_mutation BEFORE UPDATE OR DELETE ON order_revisions FOR EACH ROW EXECUTE FUNCTION fn_reject_mutation()"
        }
      }
    },
    "article_votes": {
      "columns": {
        "user_id": { "dataType": "uuid", "nullable": false },
        "score": { "dataType": "smallint", "nullable": false }
      },
      "foreignKeys": {
        "article_votes_user_id_fkey": {
          "columns": ["user_id"], "referencedTable": "users",
          "referencedColumns": ["id"], "onDelete": "cascade"
        }
      }
    },
    "report_export_cursors": {
      "columns": {
        "report_type": { "dataType": "report_types", "nullable": false }
      },
      "primaryKey": { "columns": ["report_type"] }
    }
  },
  "enums": { "report_types": { "values": ["daily", "monthly"] } }
}
```

## Counterexample

`bad_revisions.changes` is nullable even though it uses `jsonb`; the other
revision requirements are present.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "bad_revisions": {
      "columns": {
        "id": { "dataType": "uuid", "nullable": false },
        "order_id": { "dataType": "uuid", "nullable": false },
        "revised_by_id": { "dataType": "uuid", "nullable": true },
        "changes": { "dataType": "jsonb", "nullable": true }
      },
      "foreignKeys": {
        "bad_revisions_order_id_fkey": {
          "columns": ["order_id"], "referencedTable": "orders",
          "referencedColumns": ["id"], "onDelete": "cascade"
        },
        "bad_revisions_revised_by_id_fkey": {
          "columns": ["revised_by_id"], "referencedTable": "users",
          "referencedColumns": ["id"], "onDelete": "set null"
        }
      },
      "triggers": {
        "reject_revision_mutation": {
          "definition": "CREATE TRIGGER reject_revision_mutation BEFORE UPDATE OR DELETE ON bad_revisions FOR EACH ROW EXECUTE FUNCTION fn_reject_mutation()"
        }
      }
    }
  }
}
```

`legacy_revisions.changes` uses `json` instead of `jsonb`; its nullability,
foreign keys, and trigger meet the other requirements.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "legacy_revisions": {
      "columns": {
        "id": { "dataType": "uuid", "nullable": false },
        "order_id": { "dataType": "uuid", "nullable": false },
        "revised_by_id": { "dataType": "uuid", "nullable": true },
        "changes": { "dataType": "json", "nullable": false }
      },
      "foreignKeys": {
        "legacy_revisions_order_id_fkey": {
          "columns": ["order_id"], "referencedTable": "orders",
          "referencedColumns": ["id"], "onDelete": "cascade"
        },
        "legacy_revisions_revised_by_id_fkey": {
          "columns": ["revised_by_id"], "referencedTable": "users",
          "referencedColumns": ["id"], "onDelete": "set null"
        }
      },
      "triggers": {
        "reject_revision_mutation": {
          "definition": "CREATE TRIGGER reject_revision_mutation BEFORE UPDATE OR DELETE ON legacy_revisions FOR EACH ROW EXECUTE FUNCTION fn_reject_mutation()"
        }
      }
    }
  }
}
```

`unprotected_revisions` has the required columns and foreign keys but no
reject trigger.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "unprotected_revisions": {
      "columns": {
        "id": { "dataType": "uuid", "nullable": false },
        "order_id": { "dataType": "uuid", "nullable": false },
        "revised_by_id": { "dataType": "uuid", "nullable": true },
        "changes": { "dataType": "jsonb", "nullable": false }
      },
      "foreignKeys": {
        "unprotected_revisions_order_id_fkey": {
          "columns": ["order_id"], "referencedTable": "orders",
          "referencedColumns": ["id"], "onDelete": "cascade"
        },
        "unprotected_revisions_revised_by_id_fkey": {
          "columns": ["revised_by_id"], "referencedTable": "users",
          "referencedColumns": ["id"], "onDelete": "set null"
        }
      }
    }
  }
}
```

`comment_votes.user_id` is `ON DELETE SET NULL`.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "comment_votes": {
      "columns": {
        "user_id": { "dataType": "uuid", "nullable": false },
        "score": { "dataType": "smallint", "nullable": false }
      },
      "foreignKeys": {
        "comment_votes_user_id_fkey": {
          "columns": ["user_id"], "referencedTable": "users",
          "referencedColumns": ["id"], "onDelete": "set null"
        }
      }
    }
  }
}
```

`content_votes` has `target_table`.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "content_votes": {
      "columns": {
        "user_id": { "dataType": "uuid", "nullable": false },
        "score": { "dataType": "smallint", "nullable": false },
        "target_table": { "dataType": "text", "nullable": false }
      },
      "foreignKeys": {
        "content_votes_user_id_fkey": {
          "columns": ["user_id"], "referencedTable": "users",
          "referencedColumns": ["id"], "onDelete": "cascade"
        }
      }
    }
  }
}
```

`sync_cursors` is keyed by `cursor_name text` instead of a UUID.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "sync_cursors": {
      "columns": { "cursor_name": { "dataType": "text", "nullable": false } },
      "primaryKey": { "columns": ["cursor_name"] }
    }
  }
}
```

`order_history` matches the banned history pattern.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": { "order_history": { "columns": {} } }
}
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-table-shape.md).
