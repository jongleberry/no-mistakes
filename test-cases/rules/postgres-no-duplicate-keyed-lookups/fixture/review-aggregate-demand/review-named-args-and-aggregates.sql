SELECT count((SELECT 1 FROM my_table_fn(arg_name => 2)))
FROM (VALUES (1)) outer_t(arg_name);

SELECT 1
FROM (VALUES (1)) outer_t(x)
WHERE EXISTS (
    SELECT 1
    FROM (VALUES (1)) mid_t(y)
    WHERE EXISTS (
        SELECT 1
        FROM (VALUES (2)) child_t(z)
        HAVING count(x) > 0
    )
);

SELECT max(a > b) FROM view_people v WHERE v.id = 1;
SELECT max(v.id) FROM view_people v WHERE v.id = 1;

SELECT to_jsonb(v.*)
FROM view_people v
CROSS JOIN LATERAL my_table_fn(id => 1, extra => 2) t
WHERE v.id = 1;

SELECT to_jsonb(v.*)
FROM view_people v
WHERE v.id = 1
  AND EXISTS (SELECT 1 FROM notes n HAVING count(v.id) > 0);
