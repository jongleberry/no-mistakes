SELECT r.id, (SELECT c.depth FROM corals c
 WHERE (c.reef_id, c.hue)::reef_key = (r.id, r.hue)::reef_key LIMIT 1) FROM reefs r;
