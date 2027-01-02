import { query } from "@example/db";
query("/* q */ EXPLAIN ANALYZE INSERT INTO accounts (id) VALUES ( ON CONFLICT (id) DO NOTHING FOR UPDATE !!!");
