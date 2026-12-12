SET search_path TO public;
CREATE TABLE public.events (event_id integer, details text);
CREATE TABLE public.owners (event_id integer, label text);
CREATE VIEW public.event_rows AS
    SELECT e.* FROM events e JOIN owners o ON e.event_id = o.event_id;
ALTER TABLE public.events ADD COLUMN later text;

CREATE TABLE public.pg_jobs (job_id integer, payload text);
CREATE VIEW public.job_rows AS SELECT * FROM pg_jobs;
ALTER TABLE public.pg_jobs ADD COLUMN added text;

CREATE VIEW public.explicit_flag AS
    SELECT name FROM pg_settings WHERE setting = 'on'::text;
CREATE VIEW public.cast_flag AS
    SELECT name FROM pg_settings WHERE setting = pg_catalog.text('on');
