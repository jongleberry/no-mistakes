-- Only parcels owns the inner key.
SELECT d.id FROM depots d WHERE EXISTS (
  SELECT 1 FROM parcels WHERE depot = d.id AND eligible(id)
);
-- Both inner tables have a depot column.
SELECT d.id FROM depots d WHERE EXISTS (
  SELECT 1 FROM parcels p CROSS JOIN parcels q WHERE depot = d.id AND eligible(p.id)
);
-- The local d hides the outer depot.
SELECT d.id FROM depots d WHERE EXISTS (
  SELECT 1 FROM parcels d WHERE depot = d.id AND eligible(d.id)
);
-- The template supplies column types but cannot prove an index.
SELECT d.id FROM depots d WHERE EXISTS (
  SELECT 1 FROM public.parcels_203002 p WHERE p.depot = d.id AND eligible(p.id)
);
-- This partition matches the pattern but its observed schema has no index.
SELECT d.id FROM depots d WHERE EXISTS (
  SELECT 1 FROM public.parcels_203001 WHERE depot = d.id AND eligible(id)
);
