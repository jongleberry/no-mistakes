CREATE TABLE public.parcels (
  region integer PRIMARY KEY,
  related_region integer,
  label text,
  details jsonb
) PARTITION BY RANGE (region);
CREATE TABLE public.parcels_north PARTITION OF public.parcels FOR VALUES FROM (1) TO (10);
ALTER TABLE public.parcels_north
  ADD FOREIGN KEY (related_region) REFERENCES public.parcels (region);
CREATE INDEX parcels_label_idx ON ONLY public.parcels (label);
CREATE TABLE public.reservations (id integer PRIMARY KEY, candidate_id integer);
CREATE TABLE public.booking_flags (flag integer PRIMARY KEY);
CREATE VIEW public.booking_labels AS
  SELECT candidate_id, id FROM public.reservations;

DO $$ BEGIN
  IF current_setting('migration.retire_indexes', true) = 'on' THEN
    DROP INDEX public.parcels_label_idx;
  END IF;
END $$;

CREATE SCHEMA archive;
CREATE TABLE archive.booking_labels (candidate_id integer);
CREATE TABLE archive.reservations (label integer);
