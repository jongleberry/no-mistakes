SELECT id FROM jobs;
SELECT count(*) FROM jobs;
WITH recent AS (SELECT id FROM jobs) SELECT * FROM recent;
SELECT * FROM generate_series(1, 3);
SELECT * FROM information_schema.tables;
