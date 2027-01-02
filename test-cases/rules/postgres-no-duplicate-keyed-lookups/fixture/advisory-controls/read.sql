-- Mandatory correlation in either order is a key lookup.
SELECT d.id FROM depots d WHERE EXISTS (
  SELECT 1 FROM parcels p WHERE d.id = p.depot AND p.id::text = $1
);
-- A local alias shadows the outer one.
SELECT d.id FROM depots d WHERE EXISTS (
  SELECT 1 FROM parcels d WHERE d.depot = d.id AND d.id::text = $1
);
-- An optional equality cannot bound the scan.
SELECT d.id FROM depots d WHERE EXISTS (
  SELECT 1 FROM parcels p WHERE (p.depot = d.id OR $2) AND p.id::text = $1
);
-- Neither a missing column nor a non-leading key proves a lookup.
SELECT d.id FROM depots d WHERE EXISTS (
  SELECT 1 FROM parcels p WHERE p.depot = d.missing AND p.id::text = $1
);
SELECT d.id FROM depots d WHERE EXISTS (
  SELECT 1 FROM parcels p WHERE p.id = d.id AND p.depot::text = $1
);
SELECT d.id FROM depots d WHERE EXISTS (
  SELECT 1 FROM parcels p JOIN parcels q ON true WHERE p.depot = d.id AND q.id::text = $1
);
SELECT id FROM parcels WHERE eligible(id, depot);
-- A record column declared as UUID is fixed for the lateral scan.
SELECT * FROM jsonb_to_recordset($1) AS batch(k uuid)
CROSS JOIN LATERAL (
  SELECT p.id FROM parcels p WHERE p.depot = batch.k AND COALESCE(p.id, p.depot) = $2
) chosen;
SELECT * FROM jsonb_to_recordset($1) AS batch(k uuid)
CROSS JOIN LATERAL (
  SELECT p.id FROM parcels p WHERE p.depot = batch.missing AND p.id::text = $2
) chosen;
SELECT * FROM jsonb_to_recordset($1) AS batch(k text)
CROSS JOIN LATERAL (
  SELECT p.id FROM parcels p WHERE p.depot = batch.k::uuid AND p.id::text = $2
) chosen;
-- The nearer derived table hides the catalog table even when its column is untyped.
SELECT d.id FROM depots d WHERE EXISTS (
  SELECT 1 FROM (SELECT $1 AS id) d WHERE EXISTS (
    SELECT 1 FROM parcels p WHERE p.depot = d.id AND p.id::text = $2
  )
);
-- Unrelated outer sources leave d.id available as a leading key bound.
SELECT d.id FROM depots d, (SELECT 1 AS n) s WHERE EXISTS (
  SELECT 1 FROM parcels p WHERE p.depot = d.id AND p.id::text = $1
);
WITH seeds AS (SELECT 1 AS n)
SELECT d.id FROM depots d, seeds WHERE EXISTS (
  SELECT 1 FROM parcels p WHERE p.depot = d.id AND p.id::text = $1
);
