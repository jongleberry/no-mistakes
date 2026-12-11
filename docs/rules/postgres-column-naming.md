<!-- cspell:ignore xuser xdelivery -->

# `postgres-column-naming`

## Why and when

Use this rule when migration replay is the source of truth for column names.
It catches a timestamp named `due`, a boolean named `active`, a foreign key
named `item_id` that points at `articles`, and a `uuid` column named
`reviewer_user_id` that has no foreign key. Deliberate exceptions stay in
`allow` or `requireForeignKey.exempt`, each with a reason.

## What it catches/requires

`typeRules` require a column whose `data_type` is one of `types` to match
`namePattern`. `nameTypeRules` are the reverse: a matching name must use one
of the listed types. Comparison is case-insensitive. A parenthetical length
or precision, such as `character varying(2048)`, `numeric(2,-3)`, or `timestamp(6) with time
zone`, matches the base type `character varying` or `timestamp with time
zone`. An array type such as `boolean[]` does not match `boolean`. Every
matching entry reports. `forbiddenColumnNames` reports the first matching
pattern. When migration replay cannot resolve a column type, the rule warns
and defers `typeRules` and `nameTypeRules` for that column. It still checks
`forbiddenColumnNames`.

A single-column foreign key, other than a column named `id`, must end with a
configured `targetSuffixes` suffix when the referenced table is listed. A column equal to the suffix without its leading `_` also matches: `user_id`
passes `_user_id`, while `xuser_id` does not. A table is
listed by its name without SQL quoting: `Users` for `"Users"`, and `other.Users`
for a schema-qualified reference.
Otherwise, when `targetMatch` is `last-word` or `full-name`, the name must end
with the referenced column and the remaining word or words must match the
singular target name. Schema-qualified references derive the default target
name from the relation after the final dot; configured `targetNames` still
match the full relation name. Repeating a referenced column of more than one word,
such as `external_id`, skips that check only when that column itself names
the target, such as `github_account_id` on `github_accounts`. With
`foreignKeys.allowReferencedColumnName: true`, the repeated key need not name
the target: `provider_user_id` on `provider_accounts`, `delivery_key` on
`delivery_records`, and `post_id` on `post_recommendations` are accepted. The
referenced key must have at least two non-empty `_` words and cannot be `id`.
The referencing name must equal the key or end in `_<key>`;
`source_delivery_key` passes, while `xdelivery_key` does not. Explicit
`targetSuffixes` still take precedence. `targetNames`
can replace that singular name using `$1`
through `$9`. This check always skips composite foreign keys. It skips
self-references unless `checkSelfReferences` is set; that option does not
enable composite-key checks.

`reservedSuffixes` require the column to be the sole column of a foreign key
to one of `tables`. With `followCompositeForeignKeys`, a composite foreign key
that leads to one of those tables also counts. `requireForeignKey` requires a
matching column to appear in some foreign key. Generated columns are always
skipped by that check. Tables matching `ignoreTablePatterns` are not checked.

## Valid example

`invoices.due_at` with type `timestamp with time zone` matches `_at$`.
`projects.owner_user_id` ends in `_user_id` when that suffix is required for
`users`; the bare `user_id` also passes. `bookmarks.article_id` referencing `articles` matches `last-word`.
`import_rows.batch_id` referencing `import_batches` matches `last-word` and
fails `full-name`. `premium_accounts.id` and a self-reference
`categories.parent_id` are skipped while `checkSelfReferences` is false.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "invoices": {
      "columns": {
        "due_at": {
          "dataType": "timestamp with time zone"
        }
      }
    },
    "users": {
      "columns": { "id": { "dataType": "uuid" } }
    },
    "premium_accounts": {
      "columns": { "id": { "dataType": "uuid" } },
      "foreignKeys": {
        "premium_accounts_user_fkey": {
          "columns": ["id"], "referencedTable": "users",
          "referencedColumns": ["id"]
        }
      }
    },
    "categories": {
      "columns": {
        "id": { "dataType": "uuid" },
        "parent_id": { "dataType": "uuid" }
      },
      "foreignKeys": {
        "categories_parent_id_fkey": {
          "columns": ["parent_id"], "referencedTable": "categories",
          "referencedColumns": ["id"]
        }
      }
    }
  }
}
```

## Counterexample

`invoices.due` (`timestamp with time zone`) does not match `_at$`.
`projects.owner_id` referencing `users` does not end in `_user_id` or
`_by_id`; `projects.xuser_id` also fails `_user_id`. With
`allowReferencedColumnName: true`, `currency` referencing `currencies.code`
and `item_id` referencing `articles.id` still fail target matching.
`bookmarks.item_id` referencing `articles` does not end in
`article_id` when `targetMatch` is `last-word`. `sessions.reviewer_user_id`
(`uuid`) with no foreign key uses a reserved `_user_id` suffix.
`comments.target_table` matches a forbidden table-name pattern.

```json
{
  "formatVersion": 2,
  "coverage": "complete",
  "tables": {
    "invoices": {
      "columns": {
        "due": {
          "dataType": "timestamp with time zone"
        }
      }
    }
  }
}
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-column-naming.md).
