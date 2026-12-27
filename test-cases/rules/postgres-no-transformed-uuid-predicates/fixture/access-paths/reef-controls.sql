-- The same bound reads one column of the inner row.
SELECT r.id, (SELECT c.depth FROM corals c WHERE (c.reef_id, c.hue)::reef_key = (r.id, c.hue)::reef_key LIMIT 1) FROM reefs r;
-- Reversed equality and explicit ROW, paired with a different index order.
SELECT r.id FROM reefs r WHERE EXISTS (SELECT 1 FROM corals c WHERE CAST(ROW(r.id, r.hue, 'pale') AS palette_key) = ROW(c.reef_id, c.hue, c.shade)::palette_key);
SELECT r.id FROM reefs r WHERE EXISTS (SELECT 1 FROM swapped c WHERE CAST(ROW(r.id, r.hue, 'pale') AS palette_key) = ROW(c.reef_id, c.hue, c.shade)::palette_key);
-- A partial index cannot prove access without its predicate.
SELECT r.id FROM reefs r WHERE EXISTS (SELECT 1 FROM shallow c WHERE (c.reef_id, c.hue)::reef_key = (r.id, r.hue)::reef_key);
-- Only the outer cast is fixed. Moving it to the inner side without a matching index still reports.
SELECT r.id FROM reefs r WHERE EXISTS (SELECT 1 FROM corals c WHERE (c.reef_id, c.hue) = (r.id, r.hue)::reef_key);
SELECT r.id FROM reefs r WHERE EXISTS (SELECT 1 FROM swapped c WHERE (c.reef_id, c.hue)::reef_key = (r.id, r.hue));
-- Same-level joins retain the UUID findings.
SELECT r.id, c.depth FROM reefs r JOIN corals c ON (c.reef_id, c.hue)::reef_key = (r.id, r.hue)::reef_key;
-- A self-correlation can bind the index. A local alias shadows the outer name.
SELECT r.depth FROM corals r WHERE EXISTS (SELECT 1 FROM corals c WHERE (c.reef_id, c.hue)::reef_key = (r.reef_id, 'amber')::reef_key);
SELECT r.depth FROM corals r WHERE EXISTS (SELECT 1 FROM corals r WHERE (r.reef_id, r.hue)::reef_key = (r.reef_id, 'amber')::reef_key);
-- Every outer field must resolve in the catalog.
SELECT r.id FROM reefs r WHERE EXISTS (SELECT 1 FROM corals c WHERE (c.reef_id, c.hue)::reef_key = (r.id, r.missing)::reef_key);
-- The same scope proof works for scalar bounds, including bare outer values.
SELECT r.id FROM reefs r WHERE EXISTS (SELECT 1 FROM corals c WHERE c.reef_id::text = r.hue);
SELECT r.id FROM reefs r WHERE EXISTS (SELECT 1 FROM swapped c WHERE c.reef_id::text = r.hue);
SELECT r.id FROM reefs r WHERE EXISTS (SELECT 1 FROM corals c WHERE c.reef_id::text = r.missing);
