import { sql } from "@example/db";
import { adapter, reopenRequests } from "./other";
export async function fixed(query, stale: { runId: string }) {
  await query(sql`UPDATE jobs SET done = true WHERE id = ${stale.runId}`);
}

// Runtime SQL must remain visible.
export async function dynamic(query, stale: { runId: string }, statement: string) {
  await query(statement);
}

// The imported helper is readable.
export async function forward(query, stale: { runId: string }) {
  await query(sql`UPDATE jobs SET done = true WHERE id = ${stale.runId}`);
  await reopenRequests(query, stale.runId);
}

export async function opaque(query, stale: { runId: string }) {
  await adapter.applyEffects(query, stale.runId);
}
