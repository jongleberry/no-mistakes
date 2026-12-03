WITH c0 AS (SELECT (SELECT * FROM supplied)),
     c1 AS (SELECT (SELECT j.* FROM (c0 a JOIN c0 b USING (k)) j)),
     c2 AS (SELECT (SELECT j.* FROM (c1 a JOIN c1 b USING (k)) j)),
     c3 AS (SELECT (SELECT j.* FROM (c2 a JOIN c2 b USING (k)) j))
SELECT (SELECT c3.* FROM c3);
