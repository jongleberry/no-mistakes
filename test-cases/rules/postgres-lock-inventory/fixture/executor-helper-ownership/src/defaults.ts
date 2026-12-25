import { write, type QueryExecutor } from "@example/db";
import { adapter, otherHelper } from "./other";
export async function fixed(id: string, delay: number, { query = write }: { query?: QueryExecutor } = {}) {
  await query(`UPDATE jobs SET delay = $1 WHERE id = $2`, [delay, id]);
}

// Runtime SQL must remain visible.
export async function dynamic(id: string, delay: number, { query = write }: { query?: QueryExecutor } = {}, statement: string) {
  await query(statement);
}

// The imported helper is readable.
export async function forward(id: string, delay: number, { query = write }: { query?: QueryExecutor } = {}) {
  await otherHelper(query, id);
}

// The adapter is external.
export async function opaque(id: string, delay: number, { query = write }: { query?: QueryExecutor } = {}) {
  await adapter.applyEffects(query, id);
}
