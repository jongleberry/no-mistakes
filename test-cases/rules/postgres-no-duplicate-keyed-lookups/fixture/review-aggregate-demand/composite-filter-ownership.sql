SELECT (SELECT jsonb_agg(o.*) FILTER (WHERE (o).x > 0)
        FROM (VALUES (1)) z(x))
FROM (VALUES (1)) o(x);
SELECT (SELECT jsonb_agg(o.*) FILTER (WHERE (z).x > 0)
        FROM (VALUES (1)) z(x))
FROM (VALUES (1)) o(x);
SELECT (SELECT jsonb_agg(o.*) FILTER (WHERE ((o).items)[z.idx] > 0)
        FROM (VALUES (1)) z(idx))
FROM (VALUES (ARRAY[2])) o(items);
