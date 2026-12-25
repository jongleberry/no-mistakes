DO $$
BEGIN
  NULL;
  SELECT DISTINCT carrier FROM parcels;
  SELECT DISTINCT weight FROM parcels;
END $$;
