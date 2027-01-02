import { query } from "@example/db";
const flag = Math.random() > 0.5;
query(`/* q */ EXPLAIN ANALYZE INSERT INTO accounts (id) VALUES (${flag ? 1 : 2} ON CONFLICT (id) DO NOTHING FOR UPDATE !!!`);
