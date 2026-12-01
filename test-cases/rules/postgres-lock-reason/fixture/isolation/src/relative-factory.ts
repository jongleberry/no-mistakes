import { beginTransaction } from "./db/factory";

export async function fromBarrel() {
  const tx = await beginTransaction({ isolationLevel: "serializable" });
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await tx.query("SELECT pg_advisory_xact_lock(1)");
}

type Options = { isolationLevel: string };
type Transaction = { query: (sql: string) => Promise<unknown> };

export async function shadowed(beginTransaction: (options: Options) => Transaction) {
  const tx = await beginTransaction({ isolationLevel: "serializable" });
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await tx.query("SELECT pg_advisory_xact_lock(2)");
}

export async function callableFromBarrel() {
  const tx = await beginTransaction({ isolationLevel: "serializable" });
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await tx("SELECT pg_advisory_xact_lock(3)");
}
