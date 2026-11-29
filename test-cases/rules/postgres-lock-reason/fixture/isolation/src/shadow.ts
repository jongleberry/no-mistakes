import { beginTransaction } from "@example/db";

type Options = { isolationLevel: string };
type Transaction = { query: (sql: string) => Promise<unknown> };

export async function shadowed(beginTransaction: (options: Options) => Transaction) {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await tx.query("SELECT pg_advisory_xact_lock(1)");
}

export async function configured() {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await tx.query("SELECT pg_advisory_xact_lock(2)");
}

export async function hoisted(localFactory: (options: Options) => Transaction) {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await tx.query("SELECT pg_advisory_xact_lock(3)");

  function beginTransaction(options: Options) {
    return localFactory(options);
  }
}
