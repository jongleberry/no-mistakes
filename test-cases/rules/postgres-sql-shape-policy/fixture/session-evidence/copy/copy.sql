CREATE TABLE public.origin_flags (active boolean);
BEGIN;
CREATE TABLE public.copied_flags (LIKE public.origin_flags);
ALTER TABLE public.copied_flags ADD COLUMN IF NOT EXISTS active integer;
SELECT COUNT(active) FROM public.copied_flags;
COMMIT;
ALTER TABLE public.origin_flags ALTER COLUMN active TYPE integer USING active::integer;
