SELECT n.id, to_jsonb(v)
FROM notes n LEFT JOIN view_people v ON v.id = n.owner_id;

SELECT n.id, (SELECT row_to_json(v) FROM view_people v WHERE v.id = n.owner_id)
FROM notes n;

SELECT n.id, (SELECT pg_catalog.to_json(v) FROM view_people v WHERE n.owner_id = v.id)
FROM notes n;

SELECT n.id, v.display_name
FROM notes n LEFT JOIN view_people v ON v.id = n.owner_id;

SELECT n.id, (SELECT display_name FROM view_people v WHERE v.id = n.owner_id)
FROM notes n;

SELECT n.id, to_jsonb(v)
FROM notes n LEFT JOIN view_people v ON v.id = n.owner_id
WHERE v.enabled;

SELECT n.id, to_jsonb(v)
FROM notes n LEFT JOIN view_people v ON v.id = n.owner_id
ORDER BY v.display_name;

SELECT n.id, to_jsonb(v)
FROM notes n LEFT JOIN view_people v ON v.id = n.owner_id AND v.enabled;

SELECT n.id, to_jsonb(v)
FROM notes n LEFT JOIN view_people v ON v.manager = n.owner_id;

SELECT n.id, v.display_name
FROM notes n LEFT JOIN view_summary v ON v.id = n.owner_id
WHERE v.enabled ORDER BY v.display_name;

SELECT n.id, v.display_name
FROM notes n LEFT JOIN view_missing v ON v.id = n.owner_id;

SELECT n.id, v.display_name
FROM notes n LEFT JOIN ordinary_people v ON v.id = n.owner_id;

SELECT n.id, v.display_name
FROM notes n LEFT JOIN explicit_plain v ON v.id = n.owner_id;

SELECT n.id, v.display_name
FROM notes n LEFT JOIN explicit_materialized v ON v.id = n.owner_id;

WITH view_people AS (SELECT 1 AS id, 'local' AS display_name)
SELECT n.id, v.display_name
FROM notes n LEFT JOIN view_people v ON v.id = n.owner_id;

SELECT n.id, to_jsonb(v)
FROM notes n LEFT JOIN view_people v ON v.id = n.owner_id
WHERE enabled;

SELECT n.id, to_jsonb(v) AS v
FROM notes n LEFT JOIN view_people v ON v.id = n.owner_id
ORDER BY v;

SELECT (SELECT to_jsonb(v) FROM view_people v WHERE v.id = $1);

UPDATE notes n SET display_name = v.display_name
FROM view_people v WHERE v.id = n.owner_id;

UPDATE notes n SET display_name = 'archived'
FROM view_people v WHERE v.id = n.owner_id
RETURNING to_jsonb(v);

DELETE FROM notes n USING view_people v WHERE v.id = n.owner_id
RETURNING v.display_name;

WITH view_people AS (
    SELECT v.display_name
    FROM (VALUES (1)) n(owner_id)
    JOIN view_people v ON v.id = n.owner_id
)
SELECT v.display_name
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.display_name = n.owner_id::text;

WITH RECURSIVE view_people AS (
    SELECT 1 AS id, 'local' AS display_name
    UNION ALL
    SELECT id + 1, display_name FROM view_people WHERE id < 3
)
SELECT n.owner_id, v.display_name
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id;

SELECT pg_catalog.row_to_json(v, true)
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id;

SELECT to_jsonb(v)
FROM (VALUES (1)) n(owner_id)
JOIN view_people v(id, display_name) ON v.id = n.owner_id;

SELECT to_jsonb(v)
FROM (VALUES (1)) n(owner_id)
JOIN view_people v(actual_id, id) ON v.id = n.owner_id;

SELECT to_jsonb(v) AS display_name
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id
ORDER BY display_name;

SELECT to_jsonb(v) AS display_name
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id
ORDER BY length(display_name);

SELECT to_jsonb(v),
       (SELECT display_name FROM (VALUES (1)) local(dummy))
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id;

SELECT to_jsonb(v),
       (SELECT display_name FROM (VALUES ('local')) local(display_name))
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id;

SELECT to_jsonb(v)
FROM (VALUES (1, 'a scalar')) n(owner_id, v)
JOIN view_people v ON v.id = n.owner_id;

SELECT to_jsonb(v)
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id
ORDER BY to_jsonb;

SELECT to_jsonb(display_name)
FROM (VALUES (1)) n(owner_id)
JOIN view_people AS display_name ON display_name.id = n.owner_id;

SELECT to_jsonb(display_name.*)
FROM (VALUES (1)) n(owner_id)
JOIN view_people AS display_name ON display_name.id = n.owner_id;

SELECT to_jsonb(v.*), v.enabled
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id;

SELECT v.*
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id;

SELECT j.display_name
FROM (view_people v JOIN (VALUES (1)) n(owner_id) ON v.id = n.owner_id) AS j;

SELECT to_jsonb(v)
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON true
WHERE v.id = n.owner_id;

SELECT to_jsonb(v)
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id
WHERE v.id = CAST($1 AS bigint) AND v.enabled;

SELECT (SELECT to_jsonb(v) FROM view_people v WHERE v.id = CAST($1 AS bigint));

SELECT (SELECT to_jsonb(v) FROM view_people v WHERE v.id = CAST(v.display_name AS bigint));

SELECT pg_catalog.row_to_json((v.*), true)
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id;

SELECT v.display_name
FROM notes n, view_people v
WHERE v.id = n.owner_id;

SELECT to_jsonb(v.*)
FROM notes n, view_people v
WHERE v.id = n.owner_id;

SELECT to_jsonb(v.*), display_name
FROM owner_links n JOIN view_people v ON v.id = n.owner_id;

SELECT (SELECT to_jsonb(unnest) FROM unnest(ARRAY[1]))
FROM notes n JOIN view_people unnest ON unnest.id = n.owner_id;

SELECT (SELECT to_jsonb(unnest.*) FROM (VALUES (1)) n2(dummy))
FROM notes n JOIN view_people unnest ON unnest.id = n.owner_id;

SELECT to_jsonb(v), CASE WHEN true THEN 1 ELSE 0 END
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id
ORDER BY "case";

SELECT to_jsonb(v), CASE WHEN true THEN 'a' ELSE lower('B') END
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id
ORDER BY lower;

SELECT (
    SELECT NULL::text
    UNION
    (SELECT v.display_name FROM view_people v WHERE v.id = 1)
    LIMIT 1
);

SELECT to_jsonb(app.qualified_people.*)
FROM app.qualified_people
JOIN other.qualified_people ON other.qualified_people.id = 1;

SELECT to_jsonb(app.qualified_people.*)
FROM other.qualified_people
JOIN app.qualified_people ON app.qualified_people.id = other.qualified_people.id;

UPDATE notes n
SET display_name = to_jsonb(v)::text
FROM view_people v
WHERE v.id = n.owner_id;

SELECT to_jsonb(v),
       (SELECT 1 AS display_name UNION ALL SELECT 2
        ORDER BY display_name LIMIT 1)
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id;

SELECT (
    SELECT to_jsonb(v) FROM view_without_id v WHERE id = 1
)
FROM (VALUES (1)) n(id);

SELECT (
    SELECT to_jsonb(v) FROM view_people v WHERE id = 1
)
FROM (VALUES (1)) n(id);

SELECT (SELECT to_jsonb(v) FROM view_people v WHERE v.id = -1);
SELECT (SELECT to_jsonb(v) FROM view_people v WHERE v.id = +1);
SELECT (SELECT to_jsonb(v) FROM view_people v WHERE v.id = -v.id);

SELECT to_jsonb(v),
       EXISTS ((SELECT 1 AS display_name) ORDER BY display_name LIMIT 1)
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id;

SELECT to_jsonb(v.*), v
FROM alias_columns n JOIN view_people v ON v.id = n.owner_id;

SELECT to_jsonb(v.*), v
FROM no_alias_columns n JOIN view_people v ON v.id = n.owner_id;

SELECT to_jsonb(v)
FROM view_people v
JOIN (SELECT 1 AS v) n ON v.id = 1;

SELECT to_jsonb(v.*)
FROM view_people v
JOIN (SELECT 1 AS id) n(v) ON v.id = 1;

MERGE INTO notes n
USING view_people v ON v.id = n.owner_id
WHEN MATCHED THEN UPDATE SET display_name = to_jsonb(v)::text
WHEN NOT MATCHED THEN INSERT (owner_id, display_name) VALUES (1, row_to_json(v)::text);

MERGE INTO notes n
USING view_people v ON v.id = n.owner_id
WHEN MATCHED THEN UPDATE SET display_name = v.display_name;

(SELECT to_jsonb(v.*)
 FROM (VALUES (1)) n(owner_id)
 JOIN view_people v ON v.id = n.owner_id)
ORDER BY v.display_name;

SELECT j.payload
FROM (
    notes n
    JOIN view_people v ON v.id = n.owner_id
    CROSS JOIN LATERAL (SELECT to_jsonb(v) AS payload) p
) AS j;

SELECT to_jsonb(v),
       (SELECT (SELECT 1 AS display_name) ORDER BY display_name)
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id;

SELECT to_jsonb(v.*), v, display_name
FROM opaque_columns n JOIN view_people v ON v.id = n.owner_id;

SELECT to_jsonb(v)
FROM alias_columns n JOIN view_people v ON v.id = n.owner_id;

SELECT to_jsonb(v)
FROM no_alias_columns n JOIN view_people v ON v.id = n.owner_id;

SELECT to_jsonb(v.*), to_jsonb(v)
FROM alias_columns n JOIN view_people v ON v.id = n.owner_id;

SELECT (
    WITH unused AS (SELECT 1)
    TABLE view_ids LIMIT 1
);

SELECT (
    WITH view_ids AS (SELECT 1)
    TABLE view_ids LIMIT 1
);

TABLE view_ids;

SELECT to_jsonb(v.*), 'x'::text, '1'::integer
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id
ORDER BY text, int4;

SELECT to_jsonb(v.*), (VALUES (1))
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id
ORDER BY column1;

SELECT (SELECT to_jsonb(v.*) FROM view_people v WHERE v.id = (1 + 1));
SELECT (SELECT to_jsonb(v.*) FROM view_people v WHERE v.id = (2 ^ 1));
SELECT (SELECT to_jsonb(v.*) FROM view_people v WHERE v.id = (1 + v.id));

SELECT j.*
FROM (
    (VALUES (1)) n(owner_id)
    JOIN view_people v ON v.id = n.owner_id
    CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS payload) p
) j;
SELECT j.payload
FROM (
    (VALUES (1)) n(owner_id)
    JOIN view_people v ON v.id = n.owner_id
    CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS payload) p
) j;

SELECT (SELECT to_jsonb(v) FROM explicit_plain v WHERE v.id = 1);
SELECT (SELECT to_jsonb(v.*) FROM explicit_plain v WHERE v.id = 1);

SELECT to_jsonb(v.*),
       NULL::smallint, NULL::bigint, NULL::decimal, NULL::float(8),
       NULL::double precision, NULL::bool, NULL::char,
       NULL::varchar, NULL::time, NULL::timetz, NULL::timestamp,
       NULL::timestamptz, NULL::interval, NULL::date, NULL::uuid,
       NULL::json, NULL::jsonb, NULL::bytea, NULL::text[], NULL::pg_catalog.name,
       n.owner_id::int
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id
ORDER BY int2, int8, numeric, float4, float8, bool, bpchar, varchar,
         time, timetz, timestamp, timestamptz, interval, date, uuid, jsonb,
         bytea, text, name, owner_id;

SELECT (SELECT to_jsonb(display_name) FROM view_people display_name WHERE display_name.id = 1);
SELECT (SELECT to_jsonb(display_name.*) FROM view_people display_name WHERE display_name.id = 1);

SELECT to_jsonb(v.*), (WITH named AS (SELECT 1) VALUES (1))
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id
ORDER BY column1;

SELECT to_jsonb(v.*), NOT EXISTS (SELECT 1), EXISTS (SELECT 1)
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id
ORDER BY "?column?", "exists";

SELECT (SELECT to_jsonb(v.*) FROM view_people v WHERE v.id = BIGINT '1');

SELECT j.payload, j.display_name
FROM (
    (VALUES (1)) n(owner_id)
    JOIN view_people v ON v.id = n.owner_id
    CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS payload) p
) j;
SELECT j.payload, j.owner_id
FROM (
    (VALUES (1)) n(owner_id)
    JOIN view_people v ON v.id = n.owner_id
    CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS payload) p
) j;
SELECT j.renamed_id
FROM (
    (VALUES (1)) n(owner_id)
    JOIN view_people v ON v.id = n.owner_id
    CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS payload) p
) j(owner_id, renamed_id);

SELECT (SELECT to_jsonb(v) FROM view_people v(id, display_name) WHERE v.id = 1);

SELECT to_jsonb(display_name.*),
       (SELECT to_jsonb(display_name) FROM notes a LIMIT 1)
FROM (VALUES (1)) n(owner_id)
JOIN view_people display_name ON display_name.id = n.owner_id;

SELECT to_jsonb(v)
FROM ordinary_people a(owner_id, v)
JOIN view_people v ON v.id = a.owner_id;

SELECT wrap(v => to_jsonb(v.*))
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id;

SELECT wrap(v => to_jsonb(v.*), extra => v.display_name)
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id;

SELECT to_jsonb(v.*)
FROM (view_people v CROSS JOIN (VALUES (1)) n(dummy))
WHERE v.id = 1;

SELECT to_jsonb(v.*)
FROM (view_people v CROSS JOIN (VALUES (1)) n(dummy))
WHERE v.id = 1 AND v.enabled;

SELECT j
FROM (
    (VALUES (1)) n(owner_id)
    JOIN view_people v ON v.id = n.owner_id
    CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS payload) p
) j;

SELECT j
FROM (
    (VALUES (1, 'scalar')) n(owner_id, j)
    JOIN view_people v ON v.id = n.owner_id
    CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS payload) p
) j;

SELECT j.payload
FROM (
    (VALUES (1)) n(owner_id)
    JOIN view_people v ON v.id = n.owner_id
    CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS payload) p
) j;

SELECT j
FROM (
    (view_people v JOIN (VALUES (1)) n(id) USING (id)) AS inner_join
    CROSS JOIN (VALUES ('extra')) AS x(extra)
) j;

SELECT j
FROM (
    (VALUES (1)) n(owner_id)
    JOIN view_people v ON v.id = n.owner_id
    CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS payload) p
) j(j, id, display_name, enabled, payload);

SELECT to_jsonb(v.*), j
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id
JOIN view_summary peer ON peer.id = n.owner_id
CROSS JOIN LATERAL (SELECT 'scalar' AS j) t;

SELECT to_jsonb(v.*), v
FROM (
    (VALUES (1)) n(id)
    JOIN view_people v USING (id)
);

SELECT to_jsonb(v.*), v
FROM view_people v
JOIN (VALUES (1)) n ON v.id = n.column1;

SELECT to_jsonb(v.*), v
FROM view_people v
JOIN ((SELECT 1 AS id) UNION ALL (SELECT 2)) n ON v.id = n.id;

SELECT to_jsonb(v.*), v
FROM view_people v
JOIN (SELECT * FROM (VALUES (1)) AS x(id)) n ON v.id = n.id;

SELECT to_jsonb(v.*), v
FROM view_people v JOIN (SELECT 1 + 2 AS id, 42) n ON v.id = n.id;

SELECT to_jsonb(v.*), pg_column_size(v.*)
FROM (VALUES (1)) n(owner_id) JOIN view_people v ON v.id = n.owner_id;

SELECT (TABLE public.view_ids);
SELECT (WITH local AS (VALUES (1)) TABLE local);

SELECT to_jsonb("case".*), CASE WHEN true THEN 1 END
FROM (VALUES (1)) n(owner_id) JOIN view_people AS "case" ON "case".id = n.owner_id
ORDER BY "case";

SELECT to_jsonb("array".*), ARRAY[1, 2]
FROM (VALUES (1)) n(owner_id) JOIN view_people AS "array" ON "array".id = n.owner_id
ORDER BY "array";

SELECT to_jsonb("row".*), (1, 2)
FROM (VALUES (1)) n(owner_id) JOIN view_people AS "row" ON "row".id = n.owner_id
ORDER BY "row";

SELECT to_jsonb(float4.*), CAST(1 AS real)
FROM (VALUES (1)) n(owner_id) JOIN view_people AS float4 ON float4.id = n.owner_id
ORDER BY float4;

SELECT to_jsonb(v.*), ((SELECT 1 AS wrapped))
FROM (VALUES (1)) n(owner_id) JOIN view_people v ON v.id = n.owner_id
ORDER BY wrapped;

SELECT to_jsonb(v.*) AS payload, (SELECT 1), (SELECT 1 + 2)
FROM (VALUES (1)) n(owner_id) JOIN view_people v ON v.id = n.owner_id
ORDER BY payload;

SELECT to_jsonb(v)
FROM view_people v
JOIN ((VALUES (1))) n(dummy) ON v.id = 1;

SELECT to_jsonb(v)
FROM view_people v
JOIN ((VALUES (1))) n(v) ON v.id = 1;

SELECT jsonb_agg(to_jsonb(v.*) ORDER BY to_jsonb(v.*))
FROM (VALUES (1)) n(owner_id) JOIN view_people v ON v.id = n.owner_id;

SELECT jsonb_agg(to_jsonb(v.*) ORDER BY v.display_name)
FROM (VALUES (1)) n(owner_id) JOIN view_people v ON v.id = n.owner_id;

SELECT to_jsonb(v.*)
FROM (VALUES (1)) n(owner_id) JOIN view_people v ON v.id = n.owner_id
CROSS JOIN LATERAL (VALUES (1) ORDER BY column1) local;

SELECT to_jsonb(v.*)
FROM (VALUES (1)) n(owner_id) JOIN view_people v ON v.id = n.owner_id
CROSS JOIN LATERAL ((VALUES (1)) ORDER BY column1) local;

SELECT to_jsonb(v.*)
FROM (VALUES (1)) n(owner_id) JOIN view_people v ON v.id = n.owner_id
CROSS JOIN LATERAL (VALUES (1) ORDER BY v.display_name) local;

SELECT d.payload
FROM (VALUES (0)) n(v)
CROSS JOIN (
    SELECT to_jsonb(v) AS payload
    FROM view_people v
    JOIN (VALUES (1)) k(owner_id) ON v.id = k.owner_id
) d;

SELECT d.payload
FROM (VALUES (0)) n(v)
CROSS JOIN LATERAL (
    SELECT to_jsonb(v) AS payload
    FROM view_people v
    JOIN (VALUES (1)) k(owner_id) ON v.id = k.owner_id
) d;

SELECT (SELECT d.payload FROM (VALUES (0)) n(v)
    CROSS JOIN (
        SELECT to_jsonb(v) AS payload
        FROM view_people v
        JOIN (VALUES (1)) k(owner_id) ON v.id = k.owner_id
    ) d)
FROM (VALUES ('outer scalar')) top_scope(v);

SELECT to_jsonb(v.*)
FROM (VALUES (1)) n(owner_id)
JOIN (view_people v CROSS JOIN (VALUES (1)) x(dummy)) ON v.id = n.owner_id;

SELECT to_jsonb(v.*), v.display_name
FROM (VALUES (1)) n(owner_id)
JOIN (view_people v CROSS JOIN (VALUES (1)) x(dummy)) ON v.id = n.owner_id;

SELECT to_jsonb(v.*)
FROM (VALUES (1, true)) n(id, enabled)
JOIN view_people v USING (enabled, id);

SELECT to_jsonb(v.*)
FROM (VALUES (1, true)) n(id, enabled)
JOIN view_people v USING (enabled, id) AS u;

SELECT to_jsonb(v.*)
FROM (VALUES (true)) n(enabled)
JOIN view_people v USING (enabled);

SELECT to_jsonb(v.*), v
FROM view_people v
JOIN (
    (VALUES (1, 'scalar')) x(owner_id, v)
    CROSS JOIN (VALUES (1)) y(dummy)
) j ON v.id = j.owner_id;

SELECT to_jsonb(v.*), v
FROM view_people v
JOIN (
    (VALUES (1, 'scalar')) x(owner_id, peer_col)
    CROSS JOIN (VALUES (1)) y(dummy)
) j ON v.id = j.owner_id;

SELECT display_name
FROM (
    (VALUES (1)) n(owner_id)
    JOIN view_people v ON v.id = n.owner_id
    CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS payload) p
) j;

SELECT payload
FROM (
    (VALUES (1)) n(owner_id)
    JOIN view_people v ON v.id = n.owner_id
    CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS payload) p
) j;

SELECT p.payload
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id
CROSS JOIN LATERAL (SELECT to_jsonb(v) AS payload) p
CROSS JOIN (VALUES (123)) later(v);

SELECT p.payload
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id
CROSS JOIN (VALUES (123)) earlier(v)
CROSS JOIN LATERAL (SELECT to_jsonb(v) AS payload) p;

SELECT to_jsonb(v.*), (SELECT * FROM (VALUES (1)) AS q(k))
FROM (VALUES (1)) AS n(owner_id)
JOIN view_people AS v ON v.id = n.owner_id
ORDER BY k;

SELECT to_jsonb(v.*), (SELECT * FROM (VALUES (1)) AS q)
FROM (VALUES (1)) AS n(owner_id)
JOIN view_people AS v ON v.id = n.owner_id
ORDER BY column1;

SELECT j.payload
FROM (VALUES (1)) parent(dummy)
CROSS JOIN (
    (VALUES (1)) n(owner_id)
    JOIN view_people v ON v.id = n.owner_id
    CROSS JOIN LATERAL (SELECT to_jsonb(v) AS payload) p
) j
CROSS JOIN (VALUES (123)) later(v);

SELECT j.payload
FROM (
    (VALUES (1)) n(owner_id)
    JOIN view_people v ON v.id = n.owner_id
    CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS payload) p
) j(owner_key, person_id, public_name, active, payload)
ORDER BY public_name;

MERGE INTO notes n
USING view_people v ON v.id = n.owner_id
WHEN MATCHED AND n.owner_id = 1 THEN DELETE
WHEN MATCHED THEN UPDATE SET display_name = row_to_json(v.*, true)::text
WHEN NOT MATCHED THEN INSERT (owner_id, display_name) VALUES (1, to_json(v.*)::text)
RETURNING v.display_name;

SELECT percentile_disc(0.5) WITHIN GROUP (ORDER BY to_jsonb(v.*))
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id;

SELECT jsonb_agg(to_jsonb(v.*) ORDER BY n.owner_id)
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id;

SELECT to_jsonb(display_name), to_jsonb(display_name.*)
FROM view_summary s
JOIN view_ids display_name ON display_name.id = s.id;

SELECT j.display_name, j.display_name
FROM (
    (VALUES (1)) n(owner_id)
    JOIN view_people v ON v.id = n.owner_id
    CROSS JOIN LATERAL (SELECT to_jsonb(v.*) AS payload) p
) j;

SELECT *
FROM (
    (VALUES (1)) n(owner_id)
    JOIN view_people v ON v.id = n.owner_id
) j;

SELECT p.display_name
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id
CROSS JOIN LATERAL (SELECT v.*) p;

SELECT (v.*)
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id;

SELECT to_jsonb((v.*))
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id;

WITH view_ids(id) AS (VALUES (1))
SELECT (TABLE view_ids LIMIT 1);

SELECT (TABLE public.view_ids LIMIT 1);
SELECT (SELECT * FROM (VALUES (1)) v(value), (SELECT) empty_row);
SELECT (SELECT * FROM (VALUES (1)) v(value) CROSS JOIN (SELECT) empty_row);
SELECT (SELECT * FROM (SELECT 1 AS number) q);
SELECT '127.0.0.1'::inet;

SELECT to_jsonb(v.id)
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id;

SELECT to_jsonb(v.*)
FROM (VALUES (1, true)) n(owner_id, enabled)
NATURAL JOIN view_people v
WHERE v.id = n.owner_id;

SELECT to_jsonb(v.*)
FROM (VALUES (1, 1)) n(owner_id, id)
NATURAL JOIN view_people v
WHERE v.id = n.owner_id;

SELECT to_jsonb(v.*)
FROM notes n
NATURAL JOIN view_people v
WHERE v.id = n.owner_id;

SELECT to_jsonb(v.*)
FROM opaque_people n
NATURAL JOIN view_people v
WHERE v.id = n.owner_id;

SELECT to_jsonb(v.*), (SELECT display_name FROM no_alias_columns n LIMIT 1)
FROM (VALUES (1)) k(owner_id)
JOIN view_people v ON v.id = k.owner_id;

SELECT to_jsonb(v.*), (SELECT display_name FROM notes n LIMIT 1)
FROM (VALUES (1)) k(owner_id)
JOIN view_people v ON v.id = k.owner_id;

SELECT to_jsonb(v.*)
FROM (VALUES (1, true)) n(owner_id, enabled)
NATURAL JOIN (view_people v CROSS JOIN (VALUES (1)) x(extra))
WHERE v.id = n.owner_id;

SELECT to_jsonb(j)
FROM (
    view_people v
    JOIN (VALUES (1)) n(owner_id) ON v.id = n.owner_id
) j(id, public_name, enabled, owner_id)
NATURAL JOIN (VALUES (1)) x(other);

SELECT to_jsonb(j.*),
       (SELECT j.id
        FROM (VALUES (1)) a(id)
        JOIN (VALUES (1)) b(id) USING (id) AS j)
FROM (VALUES (1)) n(owner_id)
JOIN view_people j ON j.id = n.owner_id;

SELECT to_jsonb(v.*), (SELECT DATE '2000-01-01' ORDER BY "date")
FROM (VALUES (1)) n(owner_id)
JOIN view_people v(id, date, enabled) ON v.id = n.owner_id;

SELECT to_jsonb(v.*), (TABLE public.v ORDER BY v.id + 0 LIMIT 1)
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id;

SELECT to_jsonb(no_alias_columns.*), (SELECT no_alias_columns.display_name)
FROM (VALUES (1)) n(owner_id)
JOIN view_people no_alias_columns ON no_alias_columns.id = n.owner_id;

-- GROUP BY resolves the output label when no input exposes that name.
SELECT to_jsonb(v.*) AS v
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id
GROUP BY v;

-- An input column takes precedence over an output label in GROUP BY.
SELECT to_jsonb(v.*) AS display_name
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id
GROUP BY display_name, to_jsonb(v.*);

-- The table function's own alias is invisible to its arguments.
SELECT to_jsonb(v.*),
       (SELECT count(*)
        FROM generate_series(1, length(v.display_name)) AS v(i))
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id;

-- A preceding input alias is visible to the function's arguments.
SELECT to_jsonb(v.*),
       (SELECT count(*)
        FROM (VALUES ('a')) p(display_name),
             generate_series(1, length(p.display_name)) AS v(i))
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id;

-- An unbacked right input can still read a column of the left-side view.
SELECT to_jsonb(v.*)
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id
JOIN (VALUES ('Alice')) x(display_name) USING (display_name);

-- An ID-only USING equality is permitted.
SELECT to_jsonb(v.*)
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id
JOIN (VALUES (1)) x(id) USING (id);

-- A later JOIN operand cannot hide an outer reference in an earlier ON.
SELECT to_jsonb(v.*),
       (SELECT count(*) FROM (VALUES (1)) a(x)
        JOIN (VALUES (1)) b(y) ON v.display_name = 'Alice'
        CROSS JOIN (VALUES (1)) v(z))
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id;

-- The earlier ON reads the view even when a later input has the same column.
SELECT to_jsonb(v.*)
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id AND display_name = 'Alice'
CROSS JOIN (VALUES ('Alice')) later(display_name);

-- The later alias remains available in the projection.
SELECT to_jsonb(v.*), later.display_name
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id
CROSS JOIN (VALUES ('Alice')) later(display_name);

-- An aliased join's USING can read a view inside the left join output.
SELECT to_jsonb(j.*)
FROM ((VALUES (1)) n(owner_id) JOIN view_people v ON v.id = n.owner_id) j
JOIN (VALUES ('Alice')) other(display_name) USING (display_name);

-- A comma sibling cannot hide an ancestor's alias inside the JOIN ON.
SELECT to_jsonb(v.*),
       (SELECT count(*) FROM (VALUES (1)) v(x), (VALUES (1)) a(y)
        JOIN (VALUES (1)) b(z) ON v.display_name = 'Alice')
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id;

-- The scalar VALUES output supplies the ORDER BY name.
SELECT to_jsonb(v.*),
       (SELECT i.* FROM (VALUES (1)) AS i(display_name))
FROM (VALUES (1)) n(owner_id)
JOIN view_people v ON v.id = n.owner_id
ORDER BY display_name;
