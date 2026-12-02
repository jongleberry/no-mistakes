SELECT d.* FROM (VALUES (1)) o(y)
CROSS JOIN LATERAL (
  SELECT jsonb_agg(o.*) FILTER (WHERE x > 0),
         jsonb_agg(o.* ORDER BY x),
         jsonb_object_agg(x, o.*)
  FROM (VALUES (1)) z(x)
) d;
