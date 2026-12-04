SELECT (
  SELECT 1 FROM (VALUES (1)) earlier(x)
  JOIN (VALUES (1)) b(x) ON (SELECT pg_catalog.to_jsonb(earlier.*)) IS NOT NULL
  CROSS JOIN XMLTABLE(
    '/root' PASSING (SELECT ('<root>' || pg_catalog.to_jsonb(earlier.*)::text || '</root>')::xml)
    COLUMNS x text PATH '.'
  ) xt
  CROSS JOIN (VALUES (1)) later(x)
  LIMIT 1
)
FROM (VALUES (1)) ancestor(x);

SELECT (
  SELECT 1 FROM (VALUES (2)) ancestor(x), (VALUES (1)) later(x), (VALUES (1)) earlier(x)
  JOIN (VALUES (1)) b(x) ON (SELECT pg_catalog.to_jsonb(ancestor.*)) IS NOT NULL
  CROSS JOIN LATERAL (SELECT pg_catalog.to_jsonb(ancestor.*)) inside(data)
  LIMIT 1
)
FROM (VALUES (1)) ancestor(x);
