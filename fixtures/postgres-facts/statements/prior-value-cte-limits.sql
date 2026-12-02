WITH prior AS (SELECT id, score FROM ONLY scores WHERE id = $1 LIMIT 0 FOR SHARE)
UPDATE ONLY scores AS s SET score = 0 FROM prior AS p WHERE s.id = p.id RETURNING p.score;

WITH prior AS (SELECT id, score FROM ONLY scores WHERE id = $1 LIMIT $2 FOR SHARE)
UPDATE ONLY scores AS s SET score = 0 FROM prior AS p WHERE s.id = p.id RETURNING p.score;

WITH prior AS (SELECT id, score FROM ONLY scores WHERE id = $1 LIMIT 1 FOR SHARE)
UPDATE ONLY scores AS s SET score = 0 FROM prior AS p WHERE s.id = p.id RETURNING p.score;

WITH prior AS (SELECT id, score FROM ONLY scores WHERE id = $1 LIMIT NULL FOR SHARE)
UPDATE ONLY scores AS s SET score = 0 FROM prior AS p WHERE s.id = p.id RETURNING p.score;

WITH prior AS (SELECT id, score FROM ONLY scores WHERE id = $1 LIMIT ALL FOR SHARE)
UPDATE ONLY scores AS s SET score = 0 FROM prior AS p WHERE s.id = p.id RETURNING p.score;
