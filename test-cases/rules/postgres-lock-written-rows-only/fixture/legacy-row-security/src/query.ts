import { query } from "@example/db";

await query("DELETE FROM scores WHERE id IN (SELECT id FROM scores WHERE id = 1 FOR UPDATE)");
await query("WITH prior AS (SELECT id, balance FROM scores WHERE id = 1 FOR NO KEY UPDATE) UPDATE scores AS s SET balance = 0 FROM prior p WHERE s.id = p.id RETURNING p.balance");
await query("WITH locked AS (SELECT id FROM scores WHERE id = 1 FOR UPDATE) DELETE FROM scores USING locked WHERE scores.id = locked.id");
