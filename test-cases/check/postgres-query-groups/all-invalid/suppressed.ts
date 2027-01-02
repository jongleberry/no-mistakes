// no-mistakes-disable-file postgres-conflict-ordering: intentional synthetic invalid SQL
// no-mistakes-disable-file postgres-lock-ordering: intentional synthetic invalid SQL
// no-mistakes-disable-file postgres-generated-column-predicates: intentional synthetic invalid SQL
// no-mistakes-disable-file postgres-idempotent-insert: intentional synthetic invalid SQL
import { query } from "@example/db";
query("/* q */ EXPLAIN ANALYZE INSERT INTO accounts (id) VALUES ( ON CONFLICT (id) DO NOTHING FOR UPDATE !!!");
