SELECT count(i.*) FILTER (WHERE i.x > 0),
       count(i.*) FILTER (WHERE (i.*) IS NOT NULL),
       count(i.*) FILTER (
         WHERE EXISTS (
           SELECT 1 FROM (VALUES (2)) AS i(x) WHERE i.x > 0
         )
       ),
       count(i.*) FILTER (WHERE true)
FROM (VALUES (1)) AS i(x);
