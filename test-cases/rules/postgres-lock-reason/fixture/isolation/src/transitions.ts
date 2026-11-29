import { beginTransaction } from "@example/db";

export async function ignoreLateSet() {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  await tx.query(
    "SET SESSION CHARACTERISTICS AS TRANSACTION ISOLATION LEVEL SERIALIZABLE; COMMIT; SET TRANSACTION ISOLATION LEVEL READ COMMITTED",
  );
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await tx.query("SELECT pg_advisory_xact_lock(1)");
}

export async function inheritedAfterNestedSet() {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  await tx.query("SET TRANSACTION ISOLATION LEVEL READ COMMITTED");

  async function tighten() {
    await tx.query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE");
  }

  await tighten();
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await tx.query("SELECT pg_advisory_xact_lock(2)");
  await tx.commit();
}

export async function restoreCommittedDefault() {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  await tx.query(`
    SET SESSION CHARACTERISTICS AS TRANSACTION ISOLATION LEVEL SERIALIZABLE;
    COMMIT;
    SET SESSION CHARACTERISTICS AS TRANSACTION ISOLATION LEVEL READ COMMITTED;
    ROLLBACK;
    BEGIN;
  `);
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await tx.query("SELECT pg_advisory_xact_lock(11)");
}

export async function keepImplicitIsolationInsideBatch() {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  await tx.query(`
    SET SESSION CHARACTERISTICS AS TRANSACTION ISOLATION LEVEL READ COMMITTED;
    COMMIT;
    SET TRANSACTION ISOLATION LEVEL SERIALIZABLE;
    -- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
    SELECT pg_advisory_xact_lock(12);
  `);
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await tx.query("SELECT pg_advisory_xact_lock(13)");
}

export async function changeDefaultWhileImplicit() {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  await tx.query(`
    SET SESSION CHARACTERISTICS AS TRANSACTION ISOLATION LEVEL SERIALIZABLE;
    COMMIT;
    SET SESSION CHARACTERISTICS AS TRANSACTION ISOLATION LEVEL READ COMMITTED;
    -- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
    SELECT pg_advisory_xact_lock(14);
  `);
}

export async function doNotTightenActiveImplicitTransaction() {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  await tx.query(`
    SET SESSION CHARACTERISTICS AS TRANSACTION ISOLATION LEVEL READ COMMITTED;
    COMMIT;
    SET SESSION CHARACTERISTICS AS TRANSACTION ISOLATION LEVEL SERIALIZABLE;
    -- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
    SELECT pg_advisory_xact_lock(15);
  `);
}

export async function keepEndedStateAcrossCalls() {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  await tx.query("SET SESSION CHARACTERISTICS AS TRANSACTION ISOLATION LEVEL SERIALIZABLE");
  await tx.query("COMMIT WORK");
  await tx.query("SET TRANSACTION ISOLATION LEVEL READ COMMITTED");
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await tx.query("SELECT pg_advisory_xact_lock(16)");
  await tx.query("BEGIN");
  await tx.query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE");
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await tx.query("SELECT pg_advisory_xact_lock(17)");
}
