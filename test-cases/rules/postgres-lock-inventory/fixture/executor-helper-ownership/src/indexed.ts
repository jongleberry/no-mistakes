import { sql } from "@example/db";
import { adapter, otherHelper } from "./other";
export async function fixed(query: Parameters<typeof otherHelper>[0], id: string, flag: boolean) {
  await query(sql`SELECT id FROM jobs WHERE id = ${id}`);
}

// Runtime SQL must remain visible.
export async function dynamic(query: Parameters<typeof otherHelper>[0], id: string, flag: boolean, statement: string) {
  await query(statement);
}

// The imported helper is readable.
export async function forward(query: Parameters<typeof otherHelper>[0], id: string, flag: boolean) {
  await otherHelper(query, id);
  await query(sql`SELECT id FROM jobs WHERE id = ${id}`);
  await query(sql`UPDATE jobs SET claimed = true WHERE id = ${id}`);
}
export async function opaque(query: Parameters<typeof otherHelper>[0], id: string, flag: boolean) {
  await adapter.applyEffects(query, id);
}
