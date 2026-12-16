SELECT (d).* FROM (VALUES (1)) AS d(n);
SELECT (x).* FROM (SELECT 1) AS x;
SELECT (u).* FROM (SELECT 1::text) AS u;
SELECT (p).* FROM (SELECT 1) AS x, pub_holder;
SELECT (p).* FROM (SELECT 1) AS x, pub_holder, uncatalogued AS uc;
