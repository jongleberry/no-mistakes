CREATE TEMP TABLE extra_tbl (id text PRIMARY KEY, h text);
SELECT id FROM pg_temp.extra_tbl WHERE h = 'c';