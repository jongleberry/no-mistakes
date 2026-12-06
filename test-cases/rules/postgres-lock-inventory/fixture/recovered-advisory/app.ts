import { query } from "@example/db";

await query(`DO $$
BEGIN
  PERFORM pg_catalog.pg_advisory_xact_lock(42);
END $$;`);
await query(`SELECT 1;
SELECT pg_advisory_xact_lock(48);`);
