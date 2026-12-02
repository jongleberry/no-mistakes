WITH prior AS (SELECT id AS candidate, score FROM ONLY scores WHERE id = $1 ORDER BY id FOR SHARE)
UPDATE ONLY scores AS s SET score = 0 FROM prior AS p WHERE s.id = p.candidate RETURNING p.score;

WITH prior AS (SELECT id AS candidate, score FROM ONLY scores WHERE id = $1 ORDER BY scores.id FOR SHARE)
UPDATE ONLY scores AS s SET score = 0 FROM prior AS p WHERE s.id = p.candidate RETURNING p.score;

WITH prior AS (SELECT id AS candidate, score FROM ONLY scores WHERE id = $1 ORDER BY scores.score FOR SHARE)
UPDATE ONLY scores AS s SET score = 0 FROM prior AS p WHERE s.id = p.candidate RETURNING p.score;

WITH prior AS (SELECT id AS candidate, score FROM ONLY scores WHERE id = $1 ORDER BY id FOR SHARE)
UPDATE ONLY scores AS s SET score = 0 FROM prior AS p WHERE s.id = p.candidate RETURNING p.score, EXISTS (TABLE prior);

WITH prior AS (SELECT id, score AS previous FROM ONLY scores WHERE id = $1 FOR SHARE)
UPDATE ONLY scores AS s SET score = 0 FROM prior AS p WHERE s.id = p.id
RETURNING (SELECT previous FROM ((SELECT 1 AS spare) UNION ALL SELECT 2) AS v LIMIT 1);

WITH prior AS (SELECT id, score AS previous FROM ONLY scores WHERE id = $1 FOR SHARE)
UPDATE ONLY scores AS s SET score = 0 FROM prior AS p WHERE s.id = p.id
RETURNING (SELECT previous FROM ((SELECT 1 AS previous) UNION ALL SELECT 2) AS v LIMIT 1);
