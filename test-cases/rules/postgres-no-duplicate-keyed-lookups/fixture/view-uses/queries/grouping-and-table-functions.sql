SELECT to_jsonb(v.*) AS payload
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id
GROUP BY GROUPING SETS ((payload));

SELECT to_jsonb(v.*) AS payload
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id
GROUP BY ROLLUP(payload);

SELECT to_jsonb(v.*) AS payload
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id
GROUP BY CUBE(payload);

SELECT to_jsonb(v.*),
       (SELECT count(*)
        FROM JSON_TABLE(
            to_jsonb(v.display_name), '$'
            COLUMNS (value text PATH '$')
        ) AS v)
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id;

SELECT to_jsonb(v.*),
       (SELECT count(*)
        FROM XMLTABLE(
            '/r' PASSING (v.display_name::xml)
            COLUMNS value text PATH '.'
        ) AS v)
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id;

MERGE INTO notes n
USING view_people v ON n.id = v.id
WHEN NOT MATCHED THEN INSERT (id, display_name)
VALUES (v.id, v.display_name);

MERGE INTO notes n
USING view_people v ON n.id = v.id
WHEN NOT MATCHED THEN INSERT (id, display_name)
VALUES (v.id, to_jsonb(v.*)::text);

UPDATE notes n SET display_name = v.display_name
FROM view_people v
WHERE n.id = v.id
RETURNING n.id;
