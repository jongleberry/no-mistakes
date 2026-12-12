SET search_path TO public;
CREATE TABLE public.pg_class (oid oid);
CREATE VIEW public.collision AS SELECT * FROM pg_class;
CREATE VIEW public.real_call AS
    SELECT name FROM pg_settings WHERE setting = pg_catalog.text(true);
CREATE VIEW public.mixed_calls AS
    SELECT name FROM pg_settings
    WHERE setting = pg_catalog.text('on') OR setting = pg_catalog.text(false);
CREATE VIEW public.missing_at_creation AS SELECT * FROM pg_future;
CREATE TABLE public.pg_future (id integer);
CREATE VIEW public.qualified_events AS
    SELECT e.* FROM public.owners o JOIN public.events e ON e.event_id = o.event_id;
CREATE VIEW public.alias_columns AS
    SELECT e.* FROM events e(k, d, l) JOIN owners o ON e.k = o.event_id;
CREATE VIEW public.sorted_events AS
    SELECT e.* FROM events e JOIN owners o ON e.event_id = o.event_id ORDER BY label;
CREATE VIEW public.shadowed_class AS
    SELECT s.* FROM pg_class s JOIN public.pg_class a ON s.oid = a.oid;
CREATE VIEW public.alias_overlap AS
    SELECT e.* FROM events e JOIN owners details ON e.event_id = details.event_id;
