SELECT d.id FROM depots d WHERE EXISTS (
  SELECT 1 FROM parcels p WHERE p.depot = d.id AND eligible(p.id, d.id)
);
SELECT id FROM parcels WHERE uuid_extract_version(id) IS DISTINCT FROM 7;
