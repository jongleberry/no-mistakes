import { query } from "@example/db";

// A zero limit skips its body while the offset still runs.
await query("UPDATE scores SET balance = 0 WHERE EXISTS (SELECT 1 FROM jobs LIMIT 0 FOR UPDATE)");
await query("UPDATE scores SET balance = 0 WHERE EXISTS (SELECT 1 FROM jobs LIMIT 0 OFFSET (SELECT id FROM guards FOR UPDATE))");

// PostgreSQL discards scalar outputs and sort keys when simplifying EXISTS.
await query("UPDATE scores SET balance = 0 WHERE EXISTS (SELECT (SELECT id FROM guards FOR UPDATE) FROM jobs ORDER BY 1)");
await query("UPDATE scores SET balance = 0 WHERE EXISTS (SELECT (SELECT id FROM guards FOR UPDATE) FROM jobs LIMIT NULL)");
await query("UPDATE scores SET balance = 0 WHERE EXISTS (SELECT ARRAY(SELECT id FROM guards FOR UPDATE) FROM jobs)");
await query("UPDATE scores SET balance = 0 WHERE EXISTS (SELECT DISTINCT ON (id) (SELECT id FROM guards FOR UPDATE) FROM jobs ORDER BY id)");
await query("UPDATE scores SET balance = 0 WHERE EXISTS (SELECT 1 FROM jobs ORDER BY (SELECT id FROM guards FOR UPDATE))");
await query("UPDATE scores SET balance = 0 WHERE EXISTS (SELECT generate_series(1, (SELECT id FROM guards FOR UPDATE)) FROM jobs)");

// The named wait policy applies to the outer j.
await query("UPDATE scores SET balance = 0 WHERE EXISTS (SELECT 1 FROM jobs j CROSS JOIN ((SELECT id FROM guards FOR UPDATE) j CROSS JOIN (VALUES (1)) v(n)) AS nested FOR UPDATE OF j SKIP LOCKED)");

await query("MERGE INTO scores s USING jobs j ON s.id = j.id WHEN MATCHED AND EXISTS (SELECT 1 FROM guards FOR UPDATE) THEN UPDATE SET balance = 0");
await query("UPDATE scores SET balance = 0 FROM (SELECT id FROM jobs WHERE EXISTS (SELECT 1 FROM guards FOR UPDATE)) j WHERE scores.id = j.id");
await query("DELETE FROM scores USING (WITH g AS (SELECT id FROM guards FOR UPDATE) SELECT id FROM jobs WHERE EXISTS (SELECT 1 FROM g)) j WHERE scores.id = j.id");
await query("WITH changed AS (WITH locked AS (SELECT id FROM scores WHERE id = 1 FOR UPDATE) DELETE FROM scores USING locked WHERE scores.id = locked.id RETURNING scores.id) SELECT id FROM changed");

await query("DELETE FROM lock_edges.scores WHERE lock_edges.scores.id IN (SELECT lock_edges.scores.id FROM lock_edges.scores WHERE lock_edges.scores.id = 1 FOR UPDATE)");
await query("WITH locked AS (SELECT id AS candidate FROM scores WHERE id = 1 FOR UPDATE) DELETE FROM scores WHERE id IN (SELECT candidate FROM locked)");
await query("WITH locked AS (SELECT id AS candidate FROM scores WHERE id = 1 FOR UPDATE) DELETE FROM scores WHERE id IN (SELECT candidate + 1 FROM locked)");
await query("WITH locked AS (SELECT id FROM scores WHERE id = 1 FOR NO KEY UPDATE) UPDATE scores AS s SET balance = 0 FROM locked AS p WHERE s.id = p.id");
await query("WITH locked AS (SELECT id FROM scores WHERE id = 1 FOR UPDATE) UPDATE scores AS s SET balance = 0 FROM locked AS p WHERE s.id = p.id");

// RLS policy commands can select different rows. The guard remains visible.
await query("DELETE FROM secured WHERE id IN (SELECT id FROM secured WHERE id = 1 FOR UPDATE)");
await query("WITH prior AS (SELECT id, balance FROM secured WHERE id = 1 FOR NO KEY UPDATE) UPDATE secured AS s SET balance = 0 FROM prior p WHERE s.id = p.id RETURNING p.balance");

await query("WITH prior AS (SELECT id, balance FROM scores WHERE id = 1 FOR NO KEY UPDATE) UPDATE scores AS s SET payload = to_jsonb(p.*) FROM prior p WHERE s.id = p.id RETURNING p.balance");
await query("WITH prior AS (SELECT id, balance FROM scores WHERE id = 1 FOR NO KEY UPDATE) UPDATE scores AS s SET payload = to_jsonb(s.*) FROM prior p WHERE s.id = p.id RETURNING p.balance");
await query("WITH prior AS (SELECT id AS p, balance FROM scores WHERE id = 1 FOR NO KEY UPDATE) UPDATE scores AS s SET balance = 0 FROM prior p WHERE s.id = p.p RETURNING p");
await query("WITH prior AS (SELECT id, balance FROM scores WHERE id = 1 FOR NO KEY UPDATE) UPDATE scores AS s SET balance = 0 FROM prior p WHERE s.id = p.id RETURNING (SELECT to_jsonb(q) FROM LATERAL (SELECT p.*) q)");
await query("WITH prior AS (SELECT id, balance FROM scores WHERE id = 1 FOR NO KEY UPDATE) UPDATE scores AS s SET payload = (SELECT to_jsonb(q) FROM LATERAL (SELECT p.*) q) FROM prior p WHERE s.id = p.id RETURNING p.balance");
await query("WITH prior AS (SELECT id, balance AS previous FROM scores WHERE id = 1 FOR NO KEY UPDATE) UPDATE scores AS s SET balance = 0 FROM prior p WHERE s.id = p.id RETURNING (SELECT previous FROM (VALUES (1)) v(n))");
await query("WITH prior AS (SELECT id, balance AS previous FROM scores WHERE id = 1 FOR NO KEY UPDATE) UPDATE scores AS s SET balance = 0 FROM prior p WHERE s.id = p.id RETURNING (SELECT previous FROM (VALUES (1)) v(previous))");
await query("WITH prior AS (SELECT id, balance AS previous FROM scores WHERE id = 1 FOR NO KEY UPDATE) UPDATE scores AS s SET balance = (SELECT previous FROM (VALUES (1)) v(n)) FROM prior p WHERE s.id = p.id RETURNING p.previous");
await query("WITH prior AS (SELECT id, balance AS previous FROM scores WHERE id = 1 FOR NO KEY UPDATE) UPDATE scores AS s SET balance = (SELECT previous FROM (VALUES (1)) v(previous)) FROM prior p WHERE s.id = p.id RETURNING p.previous");
await query("WITH prior AS (SELECT id, balance AS previous FROM scores WHERE id = 1 FOR NO KEY UPDATE) UPDATE scores AS s SET balance = 0 FROM prior p WHERE s.id = p.id RETURNING (SELECT previous UNION ALL SELECT n FROM (VALUES (1)) v(n) LIMIT 1)");
await query("WITH prior AS (SELECT id, balance FROM scores WHERE id = 1 FOR NO KEY UPDATE) UPDATE scores AS s SET balance = 0 FROM prior p WHERE s.id = p.id RETURNING (SELECT p.balance FROM LATERAL generate_series(1, 1) p(balance))");
await query("WITH prior AS (SELECT id, balance FROM scores WHERE id = 1 FOR NO KEY UPDATE) UPDATE scores AS s SET balance = 0 FROM prior p WHERE s.id = p.id RETURNING (SELECT p.balance FROM LATERAL (SELECT p.balance) p)");
await query("WITH prior AS (SELECT id, balance FROM scores WHERE id = 1 FOR NO KEY UPDATE) UPDATE scores AS s SET balance = 0 FROM prior p WHERE s.id = p.id RETURNING (SELECT p.balance FROM (VALUES (1)) a(balance) JOIN (VALUES (1)) b(balance) USING (balance) AS p)");
await query("WITH prior AS (SELECT id, balance AS previous FROM scores WHERE id = 1 FOR NO KEY UPDATE) UPDATE scores AS s SET balance = (SELECT 1 AS previous UNION ALL SELECT 2 ORDER BY previous LIMIT 1) FROM prior p WHERE s.id = p.id RETURNING p.previous");
await query("WITH prior AS (SELECT id, balance AS previous FROM scores WHERE id = 1 FOR NO KEY UPDATE) UPDATE scores AS s SET balance = 0 FROM prior p WHERE s.id = p.id RETURNING (SELECT 1 AS previous ORDER BY previous LIMIT 1)");
await query("WITH prior AS (SELECT id AS join_id, balance AS id FROM scores WHERE id = 1 ORDER BY id FOR NO KEY UPDATE) UPDATE scores AS s SET balance = 0 FROM prior p WHERE s.id = p.join_id RETURNING p.id");
await query("WITH prior AS (SELECT id AS join_id, balance AS id FROM scores WHERE id = 1 ORDER BY join_id FOR NO KEY UPDATE) UPDATE scores AS s SET balance = 0 FROM prior p WHERE s.id = p.join_id RETURNING p.id");
await query("WITH prior AS (SELECT id, balance FROM scores WHERE id = 1 FOR NO KEY UPDATE) UPDATE scores AS s SET balance = (SELECT p.balance FROM (LATERAL (SELECT p.balance) q CROSS JOIN (VALUES (1)) v(n)) p) FROM prior p WHERE s.id = p.id RETURNING p.balance");
await query("WITH prior AS (SELECT id, balance FROM scores WHERE id = 1 FOR NO KEY UPDATE) UPDATE scores AS s SET balance = (SELECT p.balance FROM (LATERAL (SELECT 1 AS balance) q CROSS JOIN (VALUES (1)) v(n)) p) FROM prior p WHERE s.id = p.id RETURNING p.balance");
await query("WITH prior AS (SELECT id, balance AS column1 FROM scores WHERE id = 1 FOR NO KEY UPDATE) UPDATE scores AS s SET balance = (SELECT v.column1 FROM (VALUES (1) UNION ALL SELECT 2 ORDER BY column1 LIMIT 1) v) FROM prior p WHERE s.id = p.id RETURNING p.column1");
await query("WITH prior AS (SELECT id, balance FROM scores WHERE id = 1 FOR NO KEY UPDATE) UPDATE scores AS s SET balance = (SELECT g.balance FROM (VALUES (1)) p(balance), ((SELECT p.balance) q CROSS JOIN (VALUES (1)) v(n)) g) FROM prior p WHERE s.id = p.id RETURNING p.balance");
await query("WITH prior AS (SELECT id, balance FROM scores WHERE id = 1 FOR NO KEY UPDATE) UPDATE scores AS s SET balance = (SELECT g.balance FROM (VALUES (1)) p(balance), (LATERAL (SELECT p.balance) q CROSS JOIN (VALUES (1)) v(n)) g) FROM prior p WHERE s.id = p.id RETURNING p.balance");
await query("WITH prior AS (SELECT id, balance AS previous FROM scores WHERE id = 1 FOR NO KEY UPDATE) UPDATE scores AS s SET balance = (SELECT x.n FROM (VALUES (1)) x(n) JOIN (VALUES (1)) y(m) ON previous > 0 CROSS JOIN (VALUES (1)) z(previous)) FROM prior p WHERE s.id = p.id RETURNING p.previous");
await query("WITH prior AS (SELECT id, balance AS previous FROM scores WHERE id = 1 FOR NO KEY UPDATE) UPDATE scores AS s SET balance = (SELECT x.n FROM (VALUES (1)) x(n) JOIN (VALUES (1)) y(previous) ON previous > 0) FROM prior p WHERE s.id = p.id RETURNING p.previous");
await query("WITH prior AS (SELECT id, balance AS previous FROM scores WHERE id = 1 FOR NO KEY UPDATE) UPDATE scores AS s SET balance = (SELECT x.n FROM (VALUES (1)) z(previous), (VALUES (1)) x(n) JOIN (VALUES (1)) y(m) ON previous > 0) FROM prior p WHERE s.id = p.id RETURNING p.previous");

await query("WITH g AS (SELECT id FROM guards FOR UPDATE) UPDATE scores AS s SET balance = 0 FROM g WHERE s.id = g.id");
await query("WITH g AS (SELECT id FROM guards FOR UPDATE) UPDATE scores AS s SET balance = 0 FROM (SELECT id FROM g) p WHERE s.id = p.id");
await query("WITH g AS (SELECT id FROM guards FOR UPDATE) DELETE FROM scores AS s USING g WHERE s.id = g.id");
await query("WITH g AS (SELECT id FROM guards FOR UPDATE) MERGE INTO scores AS s USING g ON s.id = g.id WHEN MATCHED THEN DELETE");
await query("WITH g AS (SELECT id FROM guards FOR UPDATE) UPDATE scores AS s SET balance = 0 FROM jobs j JOIN g ON j.id = g.id WHERE s.id = g.id");
await query("WITH prior AS (SELECT id, balance FROM scores WHERE id = 1 FOR UPDATE) UPDATE scores AS s SET balance = 0 FROM prior p WHERE s.id = p.id RETURNING p.balance");
await query("WITH locked AS (SELECT id FROM secured WHERE id = 1 FOR UPDATE) DELETE FROM secured USING locked WHERE secured.id = locked.id");
await query("WITH prior AS (SELECT balance, payload FROM scores WHERE id = 1 FOR NO KEY UPDATE) UPDATE scores AS s SET balance = 0 FROM prior p WHERE s.balance = p.balance RETURNING p.payload");
await query("DELETE FROM scores WHERE balance IN (SELECT balance FROM scores WHERE balance > 0 AND balance IS NOT NULL FOR UPDATE)");
await query("DELETE FROM scores WHERE id IN (SELECT id FROM scores WHERE balance > 0 LIMIT 1 FOR UPDATE)");
await query("WITH locked AS (SELECT id FROM scores LIMIT 0 FOR UPDATE) DELETE FROM scores USING locked WHERE scores.id = locked.id");
await query("WITH locked AS (SELECT id FROM scores LIMIT 1 FOR UPDATE) DELETE FROM scores USING locked WHERE scores.id = locked.id");
await query("WITH locked AS (SELECT id FROM scores LIMIT 1 FOR NO KEY UPDATE) UPDATE scores AS s SET balance = 0 FROM locked p WHERE s.id = p.id");
await query("WITH prior AS (SELECT id, balance FROM scores WHERE id = 1 FOR NO KEY UPDATE) UPDATE scores AS s SET balance = 0 FROM prior p WHERE s.id = p.id RETURNING *");
await query("WITH locked AS (SELECT balance FROM scores WHERE balance > 0 AND balance IS NOT NULL FOR UPDATE) DELETE FROM scores USING locked WHERE scores.balance = locked.balance");
await query("WITH locked AS (SELECT id FROM scores LIMIT 0x0 FOR UPDATE) DELETE FROM scores USING locked WHERE scores.id = locked.id");
await query("UPDATE scores s SET balance = 0 FROM unnest(ARRAY(SELECT id FROM guards FOR UPDATE)) AS u(id) WHERE s.id = u.id");
await query("DELETE FROM scores s USING generate_series(1, (SELECT id FROM guards FOR UPDATE)) AS g(id) WHERE s.id = g.id");
await query("WITH prior AS (SELECT id, balance, payload AS prior_payload FROM scores WHERE id = 1 FOR NO KEY UPDATE) UPDATE scores s SET balance = 0 FROM prior p WHERE s.id = p.id RETURNING balance, p.prior_payload");
await query("WITH prior AS (SELECT id, balance, payload AS prior_payload FROM scores WHERE id = 1 FOR NO KEY UPDATE) UPDATE scores s SET balance = 0 FROM prior p WHERE s.id = p.id RETURNING p.prior_payload, balance");
await query("WITH prior AS (SELECT id, balance AS previous, payload AS prior_payload FROM scores WHERE id = 1 FOR NO KEY UPDATE) UPDATE scores s SET balance = 0 FROM prior p WHERE s.id = p.id RETURNING previous, p.prior_payload");
await query("DELETE FROM scores WHERE id IN (SELECT id FROM scores TABLESAMPLE BERNOULLI (10) WHERE balance > 0 FOR UPDATE)");
await query("WITH prior AS (SELECT id, balance FROM scores TABLESAMPLE BERNOULLI (10) WHERE id = 1 FOR SHARE) UPDATE scores AS s SET balance = 0 FROM prior p WHERE s.id = p.id RETURNING p.balance");
await query("UPDATE scores SET balance = 0 WHERE EXISTS (SELECT 1 FROM (jobs j JOIN guards g ON true) AS joined FOR UPDATE OF j)");
await query("UPDATE scores SET balance = 0 WHERE EXISTS (SELECT 1 FROM (jobs j JOIN guards g ON true) AS joined, (SELECT id FROM guards FOR UPDATE) j FOR UPDATE OF j SKIP LOCKED)");
await query("UPDATE scores SET balance = 0 WHERE EXISTS (SELECT 1 FROM (jobs j JOIN guards g ON true) AS joined FOR UPDATE OF j SKIP LOCKED)");
await query("WITH locked AS (SELECT id FROM scores WHERE balance > 0 FOR NO KEY UPDATE) UPDATE scores AS s SET balance = 0 FROM locked AS l WHERE s.id = l.id RETURNING l.id");
await query("WITH locked AS (SELECT id FROM scores WHERE balance > 0 FOR NO KEY UPDATE) UPDATE scores AS s SET balance = l.id FROM locked AS l WHERE s.id = l.id");
await query("WITH locked AS (SELECT id FROM scores WHERE balance > 0 FOR NO KEY UPDATE) UPDATE scores AS s SET balance = 0 FROM locked AS l WHERE s.id = l.id RETURNING s.id");
await query("DELETE FROM jobs WHERE EXISTS (SELECT 1 FROM (scores a CROSS JOIN (VALUES (1)) v(n)) j, guards a FOR UPDATE FOR UPDATE OF a SKIP LOCKED)");
await query("WITH scores AS (SELECT id FROM scores FOR UPDATE), changed AS (UPDATE scores SET balance = 0 RETURNING id) DELETE FROM guards WHERE id IN (SELECT id FROM changed)");
await query("WITH scores AS (SELECT id FROM scores FOR UPDATE), changed AS (UPDATE scores AS s SET balance = 0 FROM scores AS locked WHERE s.id = locked.id RETURNING s.id) DELETE FROM guards WHERE id IN (SELECT id FROM changed)");
await query("WITH prior AS (SELECT id, balance FROM scores WHERE id = 1 FOR NO KEY UPDATE) UPDATE scores AS s SET balance = (SELECT x.n FROM JSON_TABLE(to_jsonb(p.balance), '$' COLUMNS (n int PATH '$')) x CROSS JOIN (VALUES (0)) AS p(spare)) FROM prior p WHERE s.id = p.id RETURNING p.balance");
await query("WITH prior AS (SELECT id, balance FROM scores WHERE id = 1 FOR NO KEY UPDATE) UPDATE scores AS s SET balance = (SELECT x.n FROM XMLTABLE('/r' PASSING CAST(concat('<r>', p.balance, '</r>') AS xml) COLUMNS n int PATH 'text()') x CROSS JOIN (VALUES (0)) AS p(spare)) FROM prior p WHERE s.id = p.id RETURNING p.balance");
await query("WITH prior AS (SELECT id, balance FROM scores WHERE id = 1 FOR NO KEY UPDATE) UPDATE scores AS s SET balance = (SELECT x.n FROM JSON_TABLE(to_jsonb(2), '$' COLUMNS (n int PATH '$')) x CROSS JOIN (VALUES (0)) AS p(spare)) FROM prior p WHERE s.id = p.id RETURNING p.balance");
await query("DELETE FROM jobs WHERE EXISTS (SELECT 1 FROM (SELECT id FROM scores LIMIT 0) s FOR UPDATE)");
await query("DELETE FROM jobs WHERE EXISTS (SELECT 1 FROM (SELECT id FROM scores LIMIT 1) s FOR UPDATE)");
await query("DELETE FROM jobs WHERE EXISTS (SELECT 1 FROM (SELECT id FROM scores LIMIT 0 OFFSET (SELECT id FROM guards WHERE id = 1 FOR UPDATE)) s FOR UPDATE)");
await query("UPDATE scores w SET balance = 1 FROM jobs s TABLESAMPLE BERNOULLI ((SELECT id FROM guards WHERE id = 1 FOR UPDATE)) WHERE w.id = s.id");
await query("UPDATE scores w SET balance = 1 FROM jobs s TABLESAMPLE BERNOULLI (10) REPEATABLE (1) WHERE w.id = s.id");
await query("WITH prior AS (SELECT id, balance FROM scores WHERE id = 1 FOR KEY SHARE) UPDATE scores w SET balance = w.balance + 1 FROM prior p WHERE w.id = p.id RETURNING p.balance");
await query("WITH prior AS (SELECT id, balance FROM scores WHERE id = 1 FOR SHARE) UPDATE scores s SET balance = (SELECT count(*)::int FROM jobs TABLESAMPLE BERNOULLI ((SELECT p.balance)) CROSS JOIN (VALUES (0)) AS p(spare)) FROM prior p WHERE s.id = p.id RETURNING p.balance");
await query("WITH prior AS (SELECT id, balance FROM scores WHERE id = 1 FOR SHARE) UPDATE scores s SET balance = (SELECT count(*)::int FROM jobs TABLESAMPLE BERNOULLI (10) CROSS JOIN (VALUES (0)) AS p(spare)) FROM prior p WHERE s.id = p.id RETURNING p.balance");
await query("DELETE FROM jobs WHERE EXISTS (SELECT 1 AS one WINDOW w AS (ORDER BY (SELECT id FROM scores LIMIT 1 FOR UPDATE)))");
await query("DELETE FROM scores WHERE id IN (SELECT id FROM scores WHERE balance > 0 FOR UPDATE) OR balance < 0");
await query("DELETE FROM scores WHERE NOT (id IN (SELECT id FROM scores WHERE balance > 0 FOR UPDATE))");
await query("WITH prior AS (SELECT id, balance FROM scores WHERE id = 1 FOR NO KEY UPDATE) UPDATE scores s SET balance = p.id FROM prior p WHERE s.id = p.id RETURNING p.balance");
await query("WITH prior AS (SELECT id, balance FROM scores WHERE id = 1 FOR NO KEY UPDATE) UPDATE scores s SET balance = 0 FROM prior p WHERE s.id = p.id RETURNING p.id, p.balance");
await query("WITH prior AS (SELECT id AS row_key, balance FROM scores WHERE id = 1 FOR NO KEY UPDATE) UPDATE scores s SET balance = row_key FROM prior p WHERE s.id = p.row_key RETURNING p.balance");
