CREATE SCHEMA audit;
CREATE TABLE public.events (id bigint);
CREATE TABLE audit.events (id bigint);
CREATE INDEX events_id_idx ON public.events (id);
CREATE INDEX events_id_idx ON audit.events (id);
ALTER INDEX audit.events_id_idx RENAME TO renamed_events_id_idx;
