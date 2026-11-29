WITH gone AS (DELETE FROM narrow_tags RETURNING id),
     entries AS (SELECT 1 AS id)
SELECT 1 FROM entries e
WHERE (SELECT ROW(e.*) IS NOT NULL) AND
