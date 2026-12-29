import { write } from "@acme/db";

await write("EXPLAIN ANALYZE DELETE FROM sample_jobs");
