import { beginTransaction } from "@example/db";

export async function carryIsolation() {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  for (let ready = 0; ready < 2; ready++) {
    // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
    await tx.query("SELECT pg_advisory_xact_lock(2)");
  }
  for (let attempt = 0; attempt < 2; attempt++) {
    // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
    await tx.query("SELECT pg_advisory_xact_lock(1)");
    await tx.query("COMMIT; BEGIN ISOLATION LEVEL SERIALIZABLE");
  }
  await tx.commit();
}

export async function nestedTransactions(jobs: number[]) {
  for (const job of jobs) {
    async function withNamedFunction() {
      const tx = await beginTransaction({ isolationLevel: "read committed" });
      await tx.query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE");
      // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
      await tx.query("SELECT pg_advisory_xact_lock($1)", [job]);
      await tx.commit();
    }
    await withNamedFunction();

    const withArrow = async () => {
      const tx = await beginTransaction({ isolationLevel: "read committed" });
      await tx.query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE");
      // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
      await tx.query("SELECT pg_advisory_xact_lock($1)", [job]);
      await tx.commit();
    };
    await withArrow();
  }
}
