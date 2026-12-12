CREATE TABLE public.parcels (region integer, label text) PARTITION BY RANGE (region);
CREATE TABLE public.parcels_north PARTITION OF public.parcels FOR VALUES FROM (1) TO (10);
CREATE INDEX parcels_label_idx ON ONLY public.parcels (label);

DO $$ BEGIN
  IF current_setting('migration.retire_indexes', true) = 'on' THEN
    DROP INDEX public.parcels_label_idx;
  END IF;
END $$;
