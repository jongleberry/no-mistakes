CREATE TABLE public.bins (label text, code text, stable text);
CREATE TABLE public.small_bins () INHERITS (public.bins);
CREATE TABLE public.other (label text);
DO $$
BEGIN
    IF pg_is_in_recovery() THEN
        ALTER TABLE ONLY public.bins DROP COLUMN label;
        ALTER TABLE bins RENAME COLUMN code TO key_code;
        ALTER TABLE public.absent DROP COLUMN stable;
    END IF;
END $$;
SELECT set_config('search_path', 'public' || '', false);
DO $$
BEGIN
    IF pg_is_in_recovery() THEN
        ALTER TABLE other DROP COLUMN label;
    END IF;
END $$;
