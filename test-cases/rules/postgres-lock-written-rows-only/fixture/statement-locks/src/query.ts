import { query } from "@example/db";

await query("UPDATE links SET parent_id = NULL WHERE id = ANY(ARRAY(SELECT id FROM links WHERE parent_id = $1 LIMIT $2 FOR SHARE))");
await query("DELETE FROM links WHERE id IN (SELECT id FROM links WHERE parent_id = $1 FOR UPDATE)");
await query("WITH picked AS (SELECT id FROM links WHERE id = $1 FOR UPDATE) DELETE FROM links WHERE id IN (SELECT id FROM picked)");
await query("WITH prior AS (SELECT id, score AS previous FROM ONLY scores WHERE id = $1 FOR NO KEY UPDATE), updated AS (UPDATE ONLY scores SET score = $2 FROM prior WHERE scores.id = prior.id RETURNING prior.previous) SELECT * FROM updated");
await query("UPDATE links SET parent_id = NULL WHERE id = $1 AND EXISTS (SELECT 1 FROM parents WHERE id = $2 FOR SHARE)");
await query("DELETE FROM links WHERE parent_id IN (SELECT id FROM parents WHERE inactive FOR UPDATE)");
await query("/* lockParent */ SELECT id FROM parents WHERE id = $1");

await query("/* lockParent */ SELECT id FROM parents WHERE id = $1 FOR UPDATE");
await query("/* lockParent */ SELECT pg_advisory_xact_lock(id) FROM parents WHERE id = $1");
await query("DELETE FROM links WHERE id IN (SELECT id FROM links ORDER BY id LIMIT $1 FOR UPDATE SKIP LOCKED)");
await query("WITH picked AS (SELECT id FROM links ORDER BY id FOR UPDATE) UPDATE links SET parent_id = NULL FROM picked WHERE links.id = picked.id RETURNING links.id");
await query("WITH prior AS (SELECT id, score AS previous FROM ONLY scores WHERE id = $1 FOR NO KEY UPDATE) UPDATE ONLY scores SET score = prior.previous + 1 FROM prior WHERE scores.id = prior.id RETURNING prior.previous");
await query("UPDATE links SET parent_id = NULL WHERE archived OR EXISTS (SELECT 1 FROM parents WHERE id = $2 FOR SHARE)");
await query("WITH picked AS (SELECT id FROM links WHERE id = $1 FOR SHARE) UPDATE links SET parent_id = NULL FROM picked WHERE links.id = picked.id");

export async function lockProject() {
  return query("SELECT id FROM projects WHERE id = $1");
}

export async function lockThenWriteProject() {
  await query("SELECT id FROM projects WHERE id = $1 FOR UPDATE");
  await query("UPDATE projects SET archive = true WHERE id = $1");
}

await query("WITH picked AS (SELECT id FROM links WHERE id IS NOT NULL FOR UPDATE) DELETE FROM links USING picked WHERE links.id = picked.id");
await query("WITH picked AS (SELECT id FROM links WHERE id IS NOT NULL FOR UPDATE SKIP LOCKED) DELETE FROM links USING picked WHERE links.id = picked.id");

await query("UPDATE links SET parent_id = NULL WHERE id = (SELECT account_id FROM parents WHERE id = $1 FOR UPDATE)");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (SELECT 1 FROM parents WHERE id = $1 FOR UPDATE) IS TRUE");
await query("UPDATE links SET parent_id = NULL WHERE id IN (SELECT id FROM links ORDER BY id LIMIT 1 OFFSET 1 FOR UPDATE)");
await query("UPDATE links SET parent_id = NULL WHERE id IN (SELECT id FROM links FOR UPDATE NOWAIT)");
await query("WITH locked AS MATERIALIZED (SELECT id FROM links FOR UPDATE) UPDATE links SET parent_id = NULL WHERE id IN (SELECT id FROM locked WHERE id = $1)");
await query("WITH picked AS (SELECT id FROM links LIMIT 1 OFFSET 1 FOR UPDATE) UPDATE links SET parent_id = NULL FROM picked WHERE links.id = picked.id");
await query("WITH prior AS (SELECT id, score AS previous FROM ONLY scores FOR NO KEY UPDATE) UPDATE ONLY scores SET score = record_score(prior) FROM prior WHERE scores.id = prior.id RETURNING prior.previous");
await query('WITH "Locked" AS (SELECT id, score FROM ONLY scores WHERE id = $1 FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = 0 FROM "Locked" AS p WHERE s.id = p.id RETURNING p.score');

export async function chooseProject() {
  await query(process.env.UPDATED ? "/* lockPair */ SELECT 1" : "/* lockPair */ SELECT 2");
}

if (process.env.UPDATED) {
  async function lockRecord() {
    return query("SELECT id FROM records WHERE id = 1");
  }
  await lockRecord();
} else {
  async function lockRecord() {
    return query("SELECT id FROM records WHERE id = 2");
  }
  await lockRecord();
}

await query("UPDATE links SET parent_id = NULL WHERE id IN (SELECT id FROM links WHERE id = $1 FOR UPDATE)");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (SELECT 1 FROM jobs j JOIN guards g ON true FOR UPDATE OF j SKIP LOCKED FOR UPDATE OF g)");
await query('UPDATE links SET parent_id = NULL WHERE EXISTS (SELECT 1 FROM jobs "J" FOR UPDATE OF "J" SKIP LOCKED FOR UPDATE)');
await query("WITH prior AS (SELECT id, score, status FROM ONLY scores WHERE id = $1 FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = 0 FROM prior AS p WHERE s.id = p.id RETURNING p.score + 1");

await query("DELETE FROM links WHERE id IN (SELECT id FROM links ORDER BY id LIMIT 20 FOR UPDATE)");
await query("WITH shared_guard AS (SELECT id FROM parents FOR SHARE) UPDATE links SET parent_id = NULL WHERE EXISTS (SELECT 1 FROM shared_guard WHERE id = links.id) AND EXISTS (SELECT 1 FROM shared_guard WHERE id = links.parent_id)");
await query("WITH prior AS (SELECT tenant_id, score FROM ONLY scores WHERE id = $1 FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = 0 FROM prior AS p WHERE s.tenant_id = p.tenant_id RETURNING p.score");

await query("UPDATE links SET parent_id = NULL WHERE (SELECT id FROM parents WHERE id = $1 FOR UPDATE) IN (SELECT id FROM guards)");
await query("UPDATE links SET parent_id = NULL WHERE (SELECT id FROM parents WHERE id = $1 FOR UPDATE) = ANY(ARRAY(SELECT id FROM guards))");
await query("DELETE FROM links WHERE external_id IN (SELECT external_id FROM links FOR UPDATE)");
await query("DELETE FROM links WHERE external_id IN (SELECT external_id FROM links WHERE external_id IS NOT NULL FOR UPDATE)");
await query("DELETE FROM links a WHERE a.id IN (SELECT b.id FROM links b WHERE b.parent_id = a.id FOR UPDATE)");
await query("WITH prior AS (SELECT id, score FROM ONLY scores FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = 0 FROM prior AS p WHERE s.id = p.id RETURNING p.score");

await query("WITH prior AS (SELECT id, score FROM ONLY scores WHERE id = $1 FOR SHARE) UPDATE ONLY scores AS s SET score = 0 FROM prior AS p(score, id) WHERE s.id = p.id RETURNING p.score");
await query("WITH g AS (SELECT id FROM (SELECT id FROM guards FOR UPDATE) AS locked) UPDATE links SET parent_id = NULL WHERE EXISTS (SELECT 1 FROM g)");
await query("WITH picked AS (SELECT id FROM links WHERE id = $1 FOR SHARE) DELETE FROM links WHERE id IN (SELECT id FROM picked AS p(id))");
await query("WITH g AS MATERIALIZED (SELECT id FROM guards FOR UPDATE) UPDATE links SET parent_id = NULL WHERE EXISTS (SELECT 1 FROM g JOIN gates t ON t.id = g.id)");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (SELECT 1 FROM jobs j CROSS JOIN (SELECT id FROM guards) g FOR UPDATE OF j SKIP LOCKED FOR UPDATE)");
await query("WITH prior AS (SELECT id, score FROM ONLY scores WHERE id = $1 FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = 0 FROM prior AS p WHERE s.id = p.id RETURNING (SELECT p.score FROM defaults p LIMIT 1)");
await query("WITH g AS (SELECT id FROM guards FOR UPDATE) UPDATE links SET parent_id = NULL WHERE EXISTS (WITH g AS (SELECT id FROM gates) SELECT 1 FROM g)");

await query("WITH changed AS (WITH g AS (SELECT id FROM guards FOR UPDATE) UPDATE links SET parent_id = NULL WHERE EXISTS (SELECT 1 FROM g) RETURNING id) SELECT * FROM changed");
await query("WITH prior AS (SELECT id, score FROM ONLY public.scores WHERE scores.id = $1 FOR NO KEY UPDATE) UPDATE ONLY public.scores SET score = 0 FROM prior AS p WHERE scores.id = p.id RETURNING p.score");
await query("WITH prior AS (SELECT id, score AS old_score FROM ONLY scores WHERE id = $1 FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = 0 FROM prior AS p WHERE s.id = p.id RETURNING old_score");
await query("WITH prior AS (SELECT id, score FROM ONLY scores WHERE id = $1 FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = 0 FROM prior AS p WHERE p.id = s.id RETURNING p");
await query("WITH prior AS (SELECT id, score FROM ONLY scores WHERE id = $1 FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = 0 FROM prior AS p WHERE s.id = p.id RETURNING score");
await query("WITH g(guard_id) AS (SELECT id FROM guards FOR UPDATE), lookup AS (SELECT guard_id FROM g) UPDATE links SET parent_id = NULL WHERE EXISTS (SELECT 1 FROM lookup)");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (WITH c AS (SELECT id FROM guards) SELECT 1 FROM jobs j CROSS JOIN c FOR UPDATE OF j SKIP LOCKED FOR UPDATE)");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (SELECT 1 FROM public.jobs FOR UPDATE OF jobs SKIP LOCKED FOR UPDATE)");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (SELECT 1 FROM (SELECT id FROM jobs FOR UPDATE) j FOR UPDATE OF j SKIP LOCKED)");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (SELECT 1 FROM (SELECT id FROM jobs FOR UPDATE NOWAIT) j FOR UPDATE OF j SKIP LOCKED)");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (SELECT 1 FROM (jobs j CROSS JOIN guards g) FOR UPDATE OF j SKIP LOCKED FOR UPDATE)");
await query("WITH picked AS (SELECT id FROM links FOR UPDATE) DELETE FROM links USING picked WHERE links.id = picked.id");
await query("WITH picked AS (SELECT external_id FROM links FOR UPDATE) DELETE FROM links USING picked WHERE links.external_id = picked.external_id");
await query("/* clockQuery */ SELECT clock_timestamp()");
await query("/* acquireLock */ SELECT 1");

await query("UPDATE links SET parent_id = NULL WHERE NOT EXISTS (SELECT 1 FROM guards FOR SHARE)");
await query("UPDATE links SET parent_id = NULL WHERE id = ANY(ARRAY[1, 2])");
await query("UPDATE links SET parent_id = NULL WHERE id = ANY(ARRAY((SELECT id FROM links FOR SHARE)))");
await query("UPDATE links SET parent_id = NULL WHERE id IN (SELECT id FROM links WHERE id IN (SELECT id FROM guards) FOR UPDATE)");
await query("DELETE FROM links WHERE id IN (SELECT id AS key FROM links FOR UPDATE)");
await query("DELETE FROM links WHERE id IN (TABLE links)");
await query("WITH p AS (SELECT id, score FROM ONLY scores FOR NO KEY UPDATE) UPDATE scores AS s SET score = 2 FROM p WHERE s.id = p.id RETURNING p.score");
await query("WITH p AS (SELECT id, score FROM ONLY scores FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = 2 FROM p WHERE s.id > p.id RETURNING p.score");
await query("WITH p AS (SELECT id, score FROM ONLY scores FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = 2 FROM p WHERE p.id = s.id RETURNING s.score");
await query("WITH p AS (SELECT * FROM ONLY scores FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = 2 FROM p WHERE s.id = p.id RETURNING p.score");
await query("WITH p AS (SELECT id, score FROM ONLY scores FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = 2 FROM p WHERE s.score = p.id RETURNING p.score");
await query("WITH p AS (SELECT id, score FROM ONLY scores FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = record_score(p) FROM p WHERE s.id = p.id RETURNING p.score");
await query("WITH picked AS (SELECT id FROM links WHERE id = $1 FOR UPDATE), removed AS (DELETE FROM picked RETURNING id) DELETE FROM links WHERE id IN (SELECT id FROM picked)");
await query("WITH picked AS (SELECT id FROM links WHERE id = $1 FOR UPDATE), copy AS (WITH picked AS (SELECT id FROM guards) SELECT id FROM picked) DELETE FROM links WHERE id IN (SELECT id FROM picked)");
await query("WITH picked AS (SELECT id FROM links WHERE id = $1 FOR UPDATE), copy AS (WITH picked AS (SELECT id FROM picked) SELECT id FROM picked) DELETE FROM links WHERE id IN (SELECT id FROM picked)");
await query("WITH picked AS (SELECT id FROM links WHERE id = $1 FOR UPDATE), copy AS (TABLE picked) DELETE FROM links WHERE id IN (SELECT id FROM picked)");
await query("WITH picked AS (SELECT id FROM links WHERE id = $1 FOR UPDATE), changed AS (WITH picked AS (SELECT id FROM guards) UPDATE links SET parent_id = NULL WHERE EXISTS (SELECT 1 FROM picked) RETURNING id) SELECT * FROM changed");
await query("WITH prior AS (SELECT id, score AS tableoid FROM ONLY scores WHERE id = $1 FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = 0 FROM prior AS p WHERE s.id = p.id RETURNING tableoid");
await query("DELETE FROM links WHERE id IN (SELECT id FROM links WHERE id = $1 FOR UPDATE)");
await query("WITH p AS (SELECT id, score FROM ONLY scores WHERE id = $1 FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = 0 FROM p WHERE s.id = p.id RETURNING p.score");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (WITH unused AS (SELECT id FROM guards FOR UPDATE) SELECT 1)");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (WITH used AS (SELECT id FROM guards FOR UPDATE) SELECT 1 FROM used)");
await query("WITH RECURSIVE g AS (SELECT id FROM h), h AS (SELECT id FROM guards FOR UPDATE) UPDATE links SET parent_id = NULL WHERE EXISTS (SELECT 1 FROM g)");
await query("WITH scores AS (SELECT id, score FROM archived_scores WHERE id = $1 FOR NO KEY UPDATE), prior AS (SELECT id, score FROM ONLY scores WHERE id = $1 FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = 0 FROM prior AS p WHERE s.id = p.id RETURNING p.score");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (WITH RECURSIVE used AS (SELECT id FROM dependency), dependency AS (SELECT id FROM guards FOR UPDATE) TABLE used)");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (WITH RECURSIVE unused AS (SELECT id FROM guards FOR UPDATE) SELECT 1)");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (WITH used AS (SELECT id FROM guards FOR UPDATE) SELECT 1 WHERE EXISTS (TABLE used))");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (SELECT 1 FROM ((SELECT id FROM jobs FOR UPDATE) j CROSS JOIN guards g) FOR UPDATE SKIP LOCKED)");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (SELECT 1 FROM (SELECT id FROM jobs WHERE EXISTS (SELECT 1 FROM guards FOR UPDATE)) j FOR UPDATE SKIP LOCKED)");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (SELECT 1 FROM (SELECT id FROM jobs) j CROSS JOIN guards g FOR UPDATE OF j SKIP LOCKED FOR UPDATE)");
await query("DELETE FROM links WHERE id = ANY(SELECT id FROM links WHERE id IS NOT NULL FOR UPDATE)");
await query("UPDATE links SET parent_id = NULL WHERE id = ANY(array_append(ARRAY[1], (SELECT id FROM guards FOR SHARE LIMIT 1)))");
await query("UPDATE links SET parent_id = NULL WHERE id = ANY(ARRAY[(SELECT id FROM guards FOR SHARE LIMIT 1)])");
await query("WITH p AS (SELECT id, score FROM ONLY scores WHERE s.id = $1 FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = 0 FROM p WHERE s.id = p.id RETURNING p.score");
await query("WITH p AS (SELECT id, score + 1 AS total FROM ONLY scores WHERE id = $1 FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = 0 FROM p WHERE s.id = p.id RETURNING p.total");
await query("WITH p AS (SELECT id, score AS previous FROM ONLY scores WHERE id = $1 FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = previous FROM p WHERE s.id = p.id RETURNING p.previous");
await query("WITH p AS (SELECT id, score AS old_score FROM ONLY scores WHERE id = $1 FOR UPDATE) UPDATE ONLY scores AS s SET score = 0 FROM p WHERE s.id = p.id");
await query("WITH p AS (SELECT id, score AS old_score FROM ONLY scores WHERE id = $1 FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = 0 FROM (SELECT id, old_score FROM p) AS alias WHERE s.id = alias.id RETURNING alias.old_score");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (SELECT 1 FROM (SELECT id FROM jobs FOR UPDATE SKIP LOCKED) pending FOR UPDATE)");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (SELECT 1 FROM (SELECT j.id FROM jobs j CROSS JOIN guards g FOR UPDATE OF j SKIP LOCKED) pending FOR UPDATE)");
await query("WITH g AS MATERIALIZED (SELECT id FROM guards FOR UPDATE) UPDATE links SET parent_id = NULL WHERE EXISTS (WITH p AS (SELECT id FROM g), g AS (SELECT 1 AS id) SELECT 1 FROM p)");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (SELECT 1 FROM (SELECT id FROM jobs FOR UPDATE SKIP LOCKED) pending FOR UPDATE OF pending)");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (SELECT 1 FROM (WITH c AS (SELECT id FROM guards) SELECT j.id FROM jobs j CROSS JOIN c FOR UPDATE OF j SKIP LOCKED) pending FOR UPDATE)");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (WITH c AS (SELECT id FROM guards FOR UPDATE) TABLE c UNION ALL SELECT id FROM jobs)");
await query("WITH picked AS (SELECT id FROM links WHERE id = $1 FOR UPDATE), copy AS (WITH RECURSIVE picked AS (SELECT id FROM guards) SELECT id FROM picked) DELETE FROM links WHERE id IN (SELECT id FROM picked)");
await query("WITH picked AS (SELECT id FROM links WHERE id = $1 FOR UPDATE), copy AS (SELECT id FROM guards ORDER BY (SELECT max(id) FROM picked)) DELETE FROM links WHERE id IN (SELECT id FROM picked)");
await query("UPDATE links AS a SET parent_id = NULL WHERE a.id IN (SELECT b.id FROM links b WHERE b.id IS NOT NULL AND to_jsonb(a)->>'parent_id' = '4' FOR SHARE)");
await query("DELETE FROM links USING guards WHERE links.id IN (SELECT id FROM links WHERE id IS NOT NULL FOR UPDATE)");
await query("UPDATE links SET parent_id = NULL FROM guards WHERE links.id IN (SELECT id FROM links WHERE id IS NOT NULL FOR SHARE)");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (SELECT (SELECT id FROM guards FOR UPDATE) FROM jobs)");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (SELECT 1 FROM jobs WHERE (SELECT id FROM guards FOR UPDATE) = jobs.id)");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (TABLE guards FOR UPDATE)");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (TABLE guards FOR UPDATE SKIP LOCKED)");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (WITH g AS (SELECT id FROM guards) SELECT 1 FROM g FOR UPDATE NOWAIT)");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (SELECT 1 FROM (SELECT id FROM guards FOR UPDATE SKIP LOCKED) g FOR UPDATE OF g NOWAIT)");
await query("WITH p AS (SELECT id, score AS previous FROM ONLY scores WHERE id = $1 FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = 0 FROM p WHERE s.id = p.id RETURNING p.*");
await query("WITH p AS (SELECT id, score AS previous FROM ONLY scores WHERE id = $1 FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = 0 FROM p WHERE s.id = p.id RETURNING (SELECT p.previous)");
await query("WITH p AS (SELECT id, score AS previous FROM ONLY scores WHERE id = $1 FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = 0 FROM p WHERE s.id = p.id RETURNING (SELECT p.previous FROM archived_scores p)");
await query("WITH p AS (SELECT id, score AS previous FROM ONLY scores WHERE id = $1 FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = 0 FROM p WHERE s.id = p.id RETURNING s.*");
await query("WITH picked AS (SELECT id FROM links WHERE id IS NOT NULL FOR UPDATE) (WITH changed AS (DELETE FROM links WHERE id IN (SELECT id FROM picked) RETURNING id) SELECT id FROM changed)");
await query("WITH p AS (SELECT id, score FROM ONLY scores WHERE id = $1 FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = 0 FROM p, guards WHERE s.id = p.id RETURNING p.score");
await query("WITH p AS (SELECT id, score FROM ONLY scores WHERE id = $1 FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = 0 FROM p WHERE s.id = 1 RETURNING p.score");
await query("WITH p AS (SELECT id, score FROM ONLY scores WHERE id = $1 FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = 0 FROM p WHERE p.score = s.id RETURNING p.score");
await query("WITH p AS (SELECT s.id, s.score FROM ONLY scores s WHERE s.id = $1 FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = 0 FROM p WHERE s.id = p.id RETURNING p.score");
await query("WITH p AS (SELECT id FROM links WHERE id IS NOT NULL FOR UPDATE), consume AS (TABLE p UNION ALL TABLE public.links) DELETE FROM links WHERE id IN (SELECT id FROM p)");
await query("WITH p AS (SELECT id FROM links WHERE id IS NOT NULL FOR UPDATE), other AS (SELECT id FROM guards) DELETE FROM links USING p WHERE links.id = p.id");
await query("UPDATE links SET parent_id = NULL WHERE NOT EXISTS (SELECT 1 FROM guards FOR UPDATE)");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (SELECT generate_series(1, (SELECT id FROM guards WHERE id = 1 FOR UPDATE)))");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (SELECT count((SELECT id FROM guards WHERE id = 1 FOR UPDATE)))");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (SELECT (SELECT abs(id) FROM guards WHERE id = 1 FOR UPDATE) FROM jobs)");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (SELECT 1 FROM ((SELECT id FROM jobs)) AS pending FOR UPDATE)");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (SELECT 1 FROM ((SELECT id FROM jobs FOR UPDATE SKIP LOCKED)) AS pending FOR UPDATE)");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (SELECT 1 FROM ((SELECT id FROM jobs FOR UPDATE)) AS pending FOR UPDATE SKIP LOCKED)");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (TABLE public.guards FOR SHARE)");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (SELECT 1 FROM generate_series(1, 2) AS g(id) FOR UPDATE)");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (SELECT DISTINCT ON (1) (SELECT id FROM guards WHERE id = 1 FOR UPDATE) FROM jobs)");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (SELECT (SELECT id FROM guards WHERE id = 1 FOR UPDATE) FROM jobs OFFSET 1)");
await query("WITH p AS (SELECT s.id, s.score FROM ONLY scores s CROSS JOIN guards g FOR UPDATE OF s) UPDATE ONLY scores AS s SET score = 0 FROM p WHERE s.id = p.id RETURNING p.score");
await query("WITH p AS (SELECT id, score FROM (SELECT id, score FROM ONLY scores) s FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = 0 FROM p WHERE s.id = p.id RETURNING p.score");
await query("WITH p AS (SELECT id, score FROM ONLY scores WHERE id = $1 FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = 0 FROM p WHERE s.id = p.score RETURNING p.score");
await query("WITH p AS (SELECT id, score AS previous FROM ONLY scores WHERE id = $1 FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = 0 FROM p WHERE s.id = p.id RETURNING (SELECT p.previous FROM guards g CROSS JOIN (SELECT score AS previous FROM archived_scores LIMIT 1) p LIMIT 1)");
await query("WITH p AS (SELECT id, score AS previous FROM ONLY scores WHERE id = $1 FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = 0 FROM p WHERE s.id = p.id RETURNING (SELECT previous FROM (archived_scores a CROSS JOIN guards g) LIMIT 1)");
await query("WITH picked AS (SELECT id FROM links WHERE id IS NOT NULL FOR UPDATE) DELETE FROM links WHERE id IN (SELECT id FROM picked) AND EXISTS (TABLE picked)");
await query("WITH p AS (SELECT id FROM links WHERE id IS NOT NULL FOR UPDATE), other AS (SELECT id FROM guards) DELETE FROM links USING p, other WHERE links.id = p.id");
await query("WITH locked AS MATERIALIZED (SELECT id FROM links WHERE id IS NOT NULL FOR UPDATE) DELETE FROM links WHERE id IN (SELECT DISTINCT ON (id % 2) id FROM locked ORDER BY id % 2, id)");
await query("WITH locked AS MATERIALIZED (SELECT id FROM links WHERE id IS NOT NULL FOR UPDATE) DELETE FROM links WHERE id IN (SELECT DISTINCT id FROM locked)");
await query("WITH links AS MATERIALIZED (SELECT id FROM guards FOR SHARE) DELETE FROM links WHERE id IN (SELECT id FROM links WHERE id IS NOT NULL FOR SHARE)");
await query("WITH p AS (SELECT id, score AS previous FROM ONLY scores WHERE id = $1 FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = 0 FROM p WHERE s.id = p.id RETURNING (SELECT p.previous FROM (SELECT score AS previous FROM archived_scores) p ORDER BY p.previous LIMIT 1)");
await query("WITH p AS (SELECT id, score AS previous FROM ONLY scores WHERE id = $1 FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = 0 FROM p WHERE s.id = p.id RETURNING (SELECT id FROM guards ORDER BY p.previous LIMIT 1)");
const lockAnonymous = async function () {
  return query("SELECT 1");
};
const lockArrow = async () => query("SELECT 1");
await lockAnonymous();
await lockArrow();
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (SELECT (SELECT id FROM guards WHERE id = 1 FOR UPDATE) FROM jobs LIMIT 1)");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS (SELECT (SELECT id FROM guards WHERE id = 1 FOR UPDATE) FROM jobs LIMIT $1)");
await query("INSERT INTO links (id) VALUES ($1) ON CONFLICT (id) DO UPDATE SET parent_id = NULL WHERE EXISTS (SELECT 1 FROM guards WHERE id = $1 FOR UPDATE)");
await query("INSERT INTO links (id) VALUES ($1) ON CONFLICT (id) DO UPDATE SET parent_id = NULL WHERE EXISTS (SELECT 1 FROM guards WHERE id = $1 FOR UPDATE SKIP LOCKED)");
await query("INSERT INTO links (id) VALUES ($1) ON CONFLICT (id) DO NOTHING");
await query("WITH p AS (SELECT id, score AS previous FROM ONLY scores WHERE id = $1 FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = (SELECT p.score FROM archived_scores p LIMIT 1) FROM p WHERE s.id = p.id RETURNING p.previous");
await query("WITH p AS (SELECT id, score AS previous FROM ONLY scores WHERE id = $1 FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = p.previous FROM p WHERE s.id = p.id RETURNING p.previous");
await query("WITH p AS (SELECT id, score AS previous FROM ONLY scores WHERE id = $1 FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = 0 FROM p WHERE s.id = p.id RETURNING (SELECT previous)");
await query("WITH p AS (SELECT id, score AS previous FROM ONLY scores WHERE id = $1 FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = 0 FROM p WHERE s.id = p.id RETURNING (SELECT previous FROM (SELECT score AS previous FROM archived_scores) archive LIMIT 1)");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS ((SELECT a.id FROM jobs a FOR UPDATE OF a) FOR UPDATE OF a SKIP LOCKED)");
await query("UPDATE links SET parent_id = NULL WHERE EXISTS ((SELECT a.id FROM jobs a CROSS JOIN guards b FOR UPDATE) FOR UPDATE OF a SKIP LOCKED)");
await query('WITH prior AS (SELECT "ID", score FROM ONLY scores WHERE id = $1 FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = 0 FROM prior AS p WHERE s."ID" = p."ID" RETURNING p.score');
await query("WITH prior AS (SELECT id, score AS previous FROM ONLY scores WHERE id IS NOT NULL ORDER BY previous DESC LIMIT 1 FOR SHARE) UPDATE ONLY scores AS s SET score = 0 FROM prior AS p WHERE s.id = p.id RETURNING p.previous");
await query("WITH prior AS (SELECT id, score AS previous FROM ONLY scores WHERE id IS NOT NULL ORDER BY 2 DESC LIMIT 1 FOR SHARE) UPDATE ONLY scores AS s SET score = 0 FROM prior AS p WHERE s.id = p.id RETURNING p.previous");
await query("WITH prior AS (SELECT id, score AS previous FROM ONLY scores WHERE id IS NOT NULL ORDER BY id LIMIT 1 FOR SHARE) UPDATE ONLY scores AS s SET score = 0 FROM prior AS p WHERE s.id = p.id RETURNING p.previous");
await query("WITH prior AS (SELECT id, score FROM ONLY public.scores WHERE id = $1 FOR NO KEY UPDATE) UPDATE ONLY public.scores SET score = 0 FROM prior AS p WHERE public.scores.id = p.id RETURNING p.score");
await query("UPDATE links AS a SET parent_id = NULL FROM gates AS g JOIN gates AS h ON EXISTS (SELECT 1 FROM guards FOR UPDATE) WHERE a.id = g.id");
await query("DELETE FROM links USING gates AS g JOIN gates AS h ON EXISTS (SELECT 1 FROM guards FOR UPDATE)");
await query("DELETE FROM links WHERE id IN (SELECT id + 1 AS key FROM links FOR UPDATE)");
await query(process.env.UPDATED ? "WITH p AS (SELECT id, score FROM ONLY scores WHERE id = $1 FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = 0 FROM p WHERE s.id = p.id RETURNING p.score" : "WITH p AS (SELECT id, score FROM ONLY scores WHERE id = $1 FOR NO KEY UPDATE) UPDATE ONLY scores AS s SET score = 1 FROM p WHERE s.id = p.id RETURNING p.score");
await query("/* SQLLockProject */ SELECT 1");
await query('WITH "p.q" AS (SELECT id FROM links WHERE id IS NOT NULL FOR UPDATE) DELETE FROM links USING "p.q" WHERE links.id = "p.q".id');
