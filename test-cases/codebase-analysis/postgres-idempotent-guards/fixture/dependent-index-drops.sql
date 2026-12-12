CREATE TABLE public.shipments (region integer, label text) PARTITION BY RANGE (region);
CREATE TABLE public.shipments_north PARTITION OF public.shipments FOR VALUES FROM (1) TO (10);
CREATE INDEX shipments_label_idx ON public.shipments (label);
CREATE INDEX shipments_region_idx ON public.shipments (region);
CREATE INDEX shipments_kept_idx ON ONLY public.shipments (region, label);

CREATE TABLE public.venues (slug text);
CREATE UNIQUE INDEX venues_slug_idx ON public.venues (slug);
CREATE TABLE public.bookings (venue text REFERENCES public.venues (slug));
CREATE TABLE public.volunteers (name text);

DO $$ BEGIN
  IF current_setting('migration.retire_indexes', true) = 'on' THEN
    DROP INDEX public.shipments_label_idx;
    DROP INDEX public.shipments_region_idx;
    DROP INDEX public.venues_slug_idx CASCADE;
  END IF;
END $$;
