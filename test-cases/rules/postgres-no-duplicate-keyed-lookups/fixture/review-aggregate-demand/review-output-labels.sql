SELECT (SELECT * FROM json_each('{}'::json) ORDER BY 1 LIMIT 1);
SELECT 1, (SELECT v.* FROM notes n) FROM view_people v;
SELECT (SELECT j.* FROM notes a JOIN view_ids b USING (id) AS j);
SELECT (SELECT j.* FROM notes a JOIN view_ids b USING (id, display_name) AS j);
SELECT (SELECT * FROM f()) FROM LATERAL f();
SELECT pg_catalog.lower('x'), '1'::jsonb, '(1,2)'::point, '1'::numeric, CASE WHEN true THEN 1 ELSE 1 + 2 END;
SELECT to_jsonb(v.*) FROM view_people v CROSS JOIN (VALUES (1)) x(a) WHERE EXISTS (SELECT (v.*) FROM (VALUES (1)) p ORDER BY 1);
