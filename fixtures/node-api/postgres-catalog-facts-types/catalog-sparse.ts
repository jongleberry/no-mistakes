import type { PostgresCompleteCatalog } from "no-mistakes";

export const sparseCompleteCatalog: PostgresCompleteCatalog = {
  formatVersion: 2,
  coverage: "complete",
  schema: "public",
  tables: {
    ledger_entries: {
      relationKind: "table",
      columns: {
        id: {
          dataType: "integer",
          nullable: false,
          ordinalPosition: 1,
          defaultExpression: null,
          generated: null,
          generatedExpression: null,
        },
      },
      primaryKey: { columns: ["id"] },
      uniqueConstraints: {},
      indexes: {},
      foreignKeys: {
        ledger_entries_parent_id_fkey: {
          columns: ["parent_id"],
          referencedTable: "parents",
          referencedColumns: ["id"],
          onDelete: "NO ACTION",
          onUpdate: "NO ACTION",
          validated: true,
          deferrable: true,
        },
      },
      checkConstraints: {},
      triggers: {},
    },
  },
  functions: {},
  enums: {},
  views: {},
};

export function foreignKeyDeferrable(catalog: PostgresCompleteCatalog): boolean | undefined {
  return catalog.tables.ledger_entries.foreignKeys.ledger_entries_parent_id_fkey.deferrable;
}
