CREATE TABLE shipments (id bigint);
ALTER TABLE parcels ADD CONSTRAINT positive_id CHECK (id > 0);
ALTER TABLE parcels ADD COLUMN weight integer;
DO $$ BEGIN
  ALTER TABLE parcels ADD COLUMN width integer;
END $$;
