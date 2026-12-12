CREATE TABLE public.venues (slug text);
CREATE UNIQUE INDEX venues_slug_idx ON public.venues (slug);
CREATE TABLE public.bookings (venue text);

DO $$ BEGIN
  IF current_setting('migration.add_reference', true) = 'on' THEN
    ALTER TABLE public.bookings ADD FOREIGN KEY (venue) REFERENCES public.venues (slug);
  END IF;
  IF current_setting('migration.retire_indexes', true) = 'on' THEN
    DROP INDEX public.venues_slug_idx CASCADE;
  END IF;
END $$;
