SELECT (SELECT j.* FROM (supplied a JOIN supplied b USING (k)) j);

WITH RECURSIVE outer_cte AS (SELECT 1)
SELECT (WITH c AS (SELECT 1 AS k) SELECT (SELECT * FROM c));

WITH RECURSIVE c AS (SELECT (SELECT * FROM c))
SELECT (SELECT * FROM c);

SELECT
    (SELECT z.* FROM (VALUES (1)) a(k)
        JOIN (VALUES (1)) b(k) USING (k) AS merged
        CROSS JOIN (VALUES (2)) z(k)),
    (SELECT absent.* FROM (SELECT 1)),
    (WITH unused_cte AS (SELECT 1) (SELECT 1 AS k) ORDER BY k),
    (SELECT j.* FROM (
        (VALUES (1)) a(k) JOIN (
            (VALUES (1)) b(k) JOIN LATERAL (SELECT (SELECT a.*)) c USING (k)
        ) bc USING (k)
    ) j);

SELECT
    (SELECT j.* FROM (
        (unknown_table a JOIN (VALUES (1)) b(k) USING (k)) ab
        JOIN (VALUES (1)) c(k) USING (k)
    ) j),
    '(1,2)'::point,
    SUBSTR('example', 1, 2),
    CASE WHEN true THEN 1 ELSE CAST(2 AS TINYINT) END;
