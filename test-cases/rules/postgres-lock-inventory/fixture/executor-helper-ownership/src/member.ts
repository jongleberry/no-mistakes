import { sql, type TransactionQuery, type Row } from "@example/db";
import { adapter, otherHelper } from "./other";
export async function fixed(id: string, flag: boolean, removal: { query: TransactionQuery } & (A | B)) {
  await removal.query<Row>(sql`INSERT INTO notices (id, kind) VALUES (${id}, ${flag ? removal.kind : "stop"})`);
}
type A = { user: string, kind: string };
type B = { team: string, kind: string };
export async function dynamic(id: string, flag: boolean, removal: { query: TransactionQuery } & (A | B), statement: string) {
  await removal.query(statement);
}

// The imported helper is readable.
export async function forward(id: string, flag: boolean, removal: { query: TransactionQuery } & (A | B)) {
  await otherHelper(removal.query, id);
}

// The adapter is external.
export async function opaque(id: string, flag: boolean, removal: { query: TransactionQuery } & (A | B)) {
  await adapter.applyEffects(removal.query, id);
}
