import { query } from "@example/db";

export async function initialImplicitBatch() {
  await query(`
    SET SESSION CHARACTERISTICS AS TRANSACTION ISOLATION LEVEL READ COMMITTED;
    SET TRANSACTION ISOLATION LEVEL SERIALIZABLE;
    -- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
    SELECT pg_advisory_xact_lock(1);
  `);
}

export async function sessionDefaultAppliesToLaterTransactions() {
  await query(`
    SET SESSION CHARACTERISTICS AS TRANSACTION ISOLATION LEVEL SERIALIZABLE;
    -- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
    SELECT pg_advisory_xact_lock(2);
  `);

  await query(`
    SET SESSION CHARACTERISTICS AS TRANSACTION ISOLATION LEVEL SERIALIZABLE;
    BEGIN;
    -- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
    SELECT pg_advisory_xact_lock(3);
    COMMIT;
  `);
}

export async function initialBatchRollbackRestoresSessionDefault() {
  await query(`
    SET SESSION CHARACTERISTICS AS TRANSACTION ISOLATION LEVEL READ COMMITTED;
    BEGIN;
    ROLLBACK;
    BEGIN;
    -- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
    SELECT pg_advisory_xact_lock(4);
    ROLLBACK;
  `);
}
