SELECT (SELECT j.* FROM ((SELECT 1 AS a) l CROSS JOIN LATERAL (SELECT l.a AS id) r) j);
SELECT (SELECT j.* FROM ((VALUES (1)) l(x) JOIN (VALUES (1)) r(x) USING (x)) j);
SELECT (SELECT j.* FROM ((SELECT 1 AS x UNION SELECT 2) l JOIN (SELECT 1 AS x) r USING (x)) j);
SELECT (SELECT j.* FROM ((SELECT 1 AS x) l NATURAL JOIN (SELECT 1 AS x) r) j);
SELECT (SELECT j.* FROM ((WITH s AS (SELECT 1 AS a) SELECT a FROM s) l NATURAL JOIN (SELECT 1 AS a) r) j(renamed));
SELECT (SELECT j.* FROM ((SELECT 1 AS a) l(a, extra) CROSS JOIN (SELECT 2 AS b) r) j);
SELECT (SELECT j.* FROM ((VALUES (1, 2), (3)) l(a, b) NATURAL JOIN (SELECT 1 AS a) r) j);
SELECT (SELECT j.* FROM ((SELECT 1 AS a) l JOIN (SELECT 1 AS b) r USING (a)) j);
SELECT (SELECT app.v.* FROM app.view_people v);
SELECT (SELECT v.* FROM app.view_people v);
SELECT (SELECT u.* FROM notes a JOIN view_ids b USING (id) AS u);
SELECT (SELECT u.* FROM notes a JOIN view_ids b USING (id, display_name) AS u);
SELECT (SELECT * FROM ((VALUES (1)) l NATURAL JOIN (VALUES (1)) r));
SELECT (SELECT x.* FROM ((VALUES (1)) x(id) CROSS JOIN (VALUES (2)) y(k)));
SELECT 1 FROM (VALUES (1)) t(a);
WITH a AS (SELECT 1 AS k), b AS (SELECT k FROM a) SELECT (SELECT j.* FROM (b JOIN (SELECT 1 AS k) r USING (k)) j);
SELECT (SELECT xmltable.* FROM XMLTABLE('/r' PASSING '<r>1</r>'::xml COLUMNS local_score int PATH '.'))
FROM (VALUES (1)) AS xmltable(score);
SELECT (SELECT json_table.* FROM JSON_TABLE('[1]'::jsonb, '$[*]' COLUMNS (local_score int PATH '$')))
FROM (VALUES (1)) AS json_table(score);
SELECT (SELECT j.* FROM (((VALUES (1)) a(k) JOIN (VALUES (2)) b(k) USING (k)) ab JOIN (VALUES (3)) c(k) USING (k)) j);
SELECT (SELECT j.* FROM ((VALUES (1)) a(k) JOIN LATERAL (SELECT a.k AS k) b USING (k)) j);
SELECT (SELECT j.* FROM (pg_catalog.generate_series(1, 2) a(k) JOIN (VALUES (1)) b(k) USING (k)) j);
SELECT (SELECT j.* FROM (public.unknown_table a JOIN (VALUES (1)) b(k) USING (k)) j);
SELECT (SELECT j.* FROM ((VALUES (1)) a(k) JOIN (VALUES (1)) b(k) USING (k)) j(k, extra));
SELECT (SELECT b.* FROM (VALUES (1)) a(k) CROSS JOIN LATERAL (SELECT (SELECT late.*)) b CROSS JOIN (VALUES (2)) late(m));
SELECT (SELECT b.* FROM (VALUES (1)) a(k) CROSS JOIN LATERAL (SELECT (SELECT a.*)) b);
SELECT (SELECT j.* FROM (((SELECT 1 AS k) ORDER BY k) AS a JOIN (VALUES (2)) b(k) USING (k)) j);
