SELECT d.* FROM (VALUES (1)) o(y)
CROSS JOIN LATERAL (
  SELECT jsonb_agg(o.*) FILTER (WHERE x > 0),
         jsonb_agg(o.* ORDER BY x),
         jsonb_object_agg(x, o.*),
         jsonb_agg(o.*) FILTER (WHERE to_jsonb(z) IS NOT NULL),
         jsonb_object_agg(z::text, o.*),
         jsonb_agg(o.* ORDER BY z)
  FROM (VALUES (1)) z(x)
) d;

SELECT d.* FROM (VALUES (1)) o(y)
CROSS JOIN LATERAL (
  SELECT jsonb_agg(o.*) FILTER (WHERE status = 'x') FROM accounts z
) d;

SELECT d.* FROM (VALUES (1)) o(y)
CROSS JOIN LATERAL (
  SELECT jsonb_agg(o.*) FILTER (WHERE status = 'x') FROM accounts z(account_id)
) d;
