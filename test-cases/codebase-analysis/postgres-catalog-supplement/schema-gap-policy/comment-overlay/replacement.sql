CREATE TABLE public.parcels (added text, removed text, changed text, observed text, inherited integer);
COMMENT ON COLUMN public.parcels.added IS 'original';
COMMENT ON COLUMN public.parcels.removed IS NULL;
COMMENT ON COLUMN public.parcels.changed IS 'original';
COMMENT ON COLUMN public.parcels.inherited IS 'catalog only';
COMMENT ON COLUMN public.parcels.observed IS 'unaffected';
DO $$
BEGIN
    IF current_setting('app.flag', true) = 'on' THEN
        ALTER TABLE public.parcels DROP COLUMN added, DROP COLUMN changed;
        ALTER TABLE public.parcels ADD COLUMN added text, ADD COLUMN changed text;
        ALTER TABLE public.parcels RENAME COLUMN removed TO previous;
        ALTER TABLE public.parcels ADD COLUMN removed text;
    END IF;
END $$;
COMMENT ON COLUMN public.parcels.changed IS 'reaffirmed';
