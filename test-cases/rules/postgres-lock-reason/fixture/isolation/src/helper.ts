import { query } from "@example/db";

export function reserve() {
  return query(`
    BEGIN ISOLATION LEVEL SERIALIZABLE;
    -- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
    SELECT reserveJob(1);
    COMMIT;
    BEGIN ISOLATION LEVEL READ COMMITTED;
    -- lock-reason: category: ux; prevents: duplicate actions; writer: request retry
    SELECT reserveJob(2);
    COMMIT;
  `);
}
