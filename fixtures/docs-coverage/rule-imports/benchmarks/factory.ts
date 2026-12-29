import { beginTransaction } from "../src/db";

await using transaction = await beginTransaction();
await transaction("EXPLAIN ANALYZE DELETE FROM sample_jobs");
await transaction.rollback();
