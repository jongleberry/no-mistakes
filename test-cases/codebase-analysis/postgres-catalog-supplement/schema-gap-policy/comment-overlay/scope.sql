CREATE TABLE public.bins (label text, code text, stable text);
CREATE TABLE public.small_bins () INHERITS (public.bins);
CREATE TABLE public.local_bins (label text) INHERITS (public.bins);
CREATE TABLE public.second (label text);
CREATE TABLE public.shared_bins () INHERITS (public.bins, public.second);
CREATE TABLE public.other (label text);
DO $$
BEGIN
    IF pg_is_in_recovery() THEN
        ALTER TABLE ONLY public.bins DROP COLUMN label;
        ALTER TABLE ONLY public.bins ADD COLUMN label text;
        ALTER TABLE public.bins DROP COLUMN label;
        ALTER TABLE public.bins ADD COLUMN label text;
        ALTER TABLE bins RENAME COLUMN code TO key_code;
        ALTER TABLE bins ADD COLUMN code text;
        ALTER TABLE public.absent DROP COLUMN stable;
    END IF;
END $$;
SELECT set_config('search_path', 'public' || '', false);
DO $$
BEGIN
    IF pg_is_in_recovery() THEN
        ALTER TABLE other DROP COLUMN label;
        ALTER TABLE other ADD COLUMN label text;
    END IF;
END $$;
