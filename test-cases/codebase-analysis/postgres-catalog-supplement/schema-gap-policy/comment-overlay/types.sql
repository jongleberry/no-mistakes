CREATE TABLE public.parcels (added text, removed text, changed text, observed text, inherited integer);
COMMENT ON COLUMN public.parcels.added IS 'new description';
COMMENT ON COLUMN public.parcels.removed IS 'temporary';
COMMENT ON COLUMN public.parcels.removed IS NULL;
COMMENT ON COLUMN public.parcels.changed IS 'current description';
COMMENT ON COLUMN public.parcels.inherited IS 'catalog only';
DO $$
BEGIN
    IF current_setting('app.flag', true) = 'on' THEN
        ALTER TABLE public.parcels ALTER COLUMN changed TYPE text[] USING ARRAY[changed];
        COMMENT ON COLUMN public.parcels.observed IS 'conditional';
    END IF;
END $$;
