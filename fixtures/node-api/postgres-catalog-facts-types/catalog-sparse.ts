import {
  postgresIdempotentInsert,
  type PostgresCompleteCatalog,
  type PostgresCompleteCatalogInput,
} from "no-mistakes";

export const sparseCompleteCatalog: PostgresCompleteCatalogInput = {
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

declare const generatedCompleteCatalog: PostgresCompleteCatalog;

void postgresIdempotentInsert({ inputs: [], catalog: sparseCompleteCatalog });
void postgresIdempotentInsert({ inputs: [], catalog: generatedCompleteCatalog });

export function foreignKeyDeferrable(catalog: PostgresCompleteCatalogInput): boolean | undefined {
  return catalog.tables.ledger_entries.foreignKeys.ledger_entries_parent_id_fkey.deferrable;
}

export function strictGeneratedCatalogFacts(catalog: PostgresCompleteCatalog): {
  tableComment: string | null;
  columnComment: string | null;
  identity: "a" | "d" | null;
  physicalPartition: {
    key: string;
    defaultOnly?: boolean;
    defaultLeafOnly?: boolean;
  } | null;
} {
  const table = catalog.tables.ledger_entries;
  return {
    tableComment: table.comment,
    columnComment: table.columns.id.comment,
    identity: table.columns.id.identity,
    physicalPartition: table.physicalPartition,
  };
}
