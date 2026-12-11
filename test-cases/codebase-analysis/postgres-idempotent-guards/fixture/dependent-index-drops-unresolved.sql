CREATE TABLE public.shipments (region integer, label text) PARTITION BY RANGE (region);
CREATE TABLE public.shipments_north (region integer, label text);
CREATE INDEX shipments_label_idx ON public.shipments (label);
CREATE TABLE public.volunteers (name text);

DO $$ BEGIN
  IF current_setting('migration.attach_north', true) = 'on' THEN
    ALTER TABLE public.shipments ATTACH PARTITION public.shipments_north FOR VALUES FROM (1) TO (10);
  END IF;
  IF current_setting('migration.retire_indexes', true) = 'on' THEN
    DROP INDEX public.shipments_label_idx;
  END IF;
END $$;
