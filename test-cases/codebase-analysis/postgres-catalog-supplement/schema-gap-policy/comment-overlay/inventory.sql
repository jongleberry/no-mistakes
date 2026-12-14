CREATE TABLE public.parcels (
    added text,
    removed text,
    changed text,
    observed text,
    LIKE public.unknown_template INCLUDING ALL
);
COMMENT ON COLUMN public.parcels.added IS 'new description';
COMMENT ON COLUMN public.parcels.removed IS NULL;
COMMENT ON COLUMN public.parcels.changed IS 'current description';
DO $$
BEGIN
    IF current_setting('server_version_num')::integer > 0 THEN
        COMMENT ON COLUMN public.parcels.observed IS 'conditional';
    END IF;
END $$;
