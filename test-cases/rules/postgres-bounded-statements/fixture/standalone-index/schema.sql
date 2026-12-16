CREATE TABLE public.lookup (id integer);
CREATE UNIQUE INDEX IF NOT EXISTS owned_seq ON public.lookup (id);
CREATE TABLE public.other (id integer);
CREATE INDEX other_idx ON public.other (id);
CREATE TABLE public.pending (id integer);
CREATE UNIQUE INDEX CONCURRENTLY pending_id ON public.pending (id);
CREATE TABLE public.subset (id integer, active boolean);
CREATE UNIQUE INDEX active_id ON public.subset (id) WHERE active;
CREATE TABLE public.events (payload jsonb);
