WITH entries AS (SELECT 1)
SELECT 1 FROM (narrow_tags JOIN entries ON true) j
WHERE (SELECT ROW(j.*) IS NOT NULL) AND
