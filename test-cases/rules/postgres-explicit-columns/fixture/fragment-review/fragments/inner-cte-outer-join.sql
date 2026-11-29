SELECT 1 FROM (narrow_tags JOIN entries ON true) j
WHERE (WITH entries AS (SELECT 1) SELECT ROW(j.*) IS NOT NULL) AND
