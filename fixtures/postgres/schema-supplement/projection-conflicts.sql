CREATE TABLE public.entries (
    id bigint GENERATED ALWAYS AS IDENTITY,
    amount integer NOT NULL DEFAULT 1,
    doubled integer GENERATED ALWAYS AS (amount * 2) STORED,
    legacy text
);
COMMENT ON TABLE public.entries IS 'migration table';
COMMENT ON COLUMN public.entries.amount IS 'migration column';
CREATE TABLE public.current_entries (id bigint);
CREATE TABLE public.cached_entries (id bigint);
CREATE TABLE public.events (id bigint) PARTITION BY RANGE (id);
CREATE TABLE public.detached_events PARTITION OF public.events DEFAULT;
ALTER TABLE public.events DETACH PARTITION public.detached_events;
CREATE TABLE public.future_events PARTITION OF public.events FOR VALUES FROM (100) TO (200);
CREATE TABLE public.copied_entries AS SELECT id FROM public.entries;
CREATE INDEX copied_entries_id_idx ON public.copied_entries (id);
CREATE SCHEMA audit;
CREATE TABLE audit.entries (id bigint);
