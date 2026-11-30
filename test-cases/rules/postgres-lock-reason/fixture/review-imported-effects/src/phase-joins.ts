import { beginTransaction } from "./db/factory";

export async function conditionalBegin(flag: boolean) {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  if (flag) {
    await tx.query("BEGIN ISOLATION LEVEL READ COMMITTED");
  }
  await tx.query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE");
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await tx.query("SELECT pg_advisory_xact_lock(41)");
}

export async function mixedTransactionAlternatives(flag: boolean) {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  const text = flag
    ? "BEGIN ISOLATION LEVEL READ COMMITTED"
    : "SET TRANSACTION ISOLATION LEVEL READ COMMITTED";
  await tx.query(text);
  await tx.query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE");
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await tx.query("SELECT pg_advisory_xact_lock(42)");
}

export async function mixedAlternativesMayStayClosed(flag: boolean) {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  await tx.query("COMMIT");
  const text = flag
    ? "BEGIN ISOLATION LEVEL READ COMMITTED"
    : "SET TRANSACTION ISOLATION LEVEL READ COMMITTED";
  await tx.query(text);
  await tx.query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE");
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await tx.query("SELECT pg_advisory_xact_lock(43)");
}
