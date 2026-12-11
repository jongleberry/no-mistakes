CREATE TABLE public.shipments (region integer, label text) PARTITION BY RANGE (region);
CREATE TABLE public.shipments_north PARTITION OF public.shipments FOR VALUES FROM (1) TO (10);
CREATE INDEX shipments_label_idx ON public.shipments (label);

DO $$ BEGIN
  IF current_setting('migration.retire_indexes', true) = 'on' THEN
    DROP INDEX public.shipments_north_label_idx;
  END IF;
END $$;
