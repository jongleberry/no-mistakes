CREATE VIEW public.event_ids AS SELECT id FROM events;
CREATE VIEW public.qualified_event_ids AS SELECT id FROM public.events;
CREATE VIEW public.qualified_stale_event_ids AS SELECT id FROM public.events;
CREATE VIEW public.stale_event_ids AS SELECT id FROM events;
CREATE VIEW public.joined_event_ids AS
    SELECT a.id FROM events a JOIN public.events b ON a.id = b.id;
SET search_path TO public, history;
CREATE VIEW public.ambiguous_event_ids AS
    SELECT a.id FROM events a JOIN public.events b ON a.id = b.id;

SET search_path TO history;
CREATE VIEW public.cross_schema_event_ids AS
    SELECT a.id FROM events a JOIN public.events b ON a.id = b.id;
CREATE VIEW public.cross_schema_event_rows AS
    SELECT pg_catalog.row_to_json(a) AS event FROM events a JOIN public.events b ON a.id = b.id;
CREATE VIEW public.stale_cross_schema_join AS
    SELECT pg_catalog.row_to_json(a) AS event FROM events a JOIN public.events b ON a.id = b.id;
CREATE VIEW public.swapped_whole_row_read AS
    SELECT pg_catalog.row_to_json(a) AS event FROM events a JOIN public.events b ON a.id = b.id;
CREATE VIEW public.system_relation_ids AS SELECT oid FROM pg_class;
CREATE VIEW public.system_relation_rows AS
    SELECT pg_catalog.row_to_json(source_row.*) AS item FROM pg_class source_row;
CREATE VIEW public.stale_system_relation_rows AS
    SELECT pg_catalog.row_to_json(source_row.*) AS item FROM pg_class source_row;

SET search_path TO "$user", public;
CREATE VIEW public.dynamic_owner_event_ids AS SELECT id FROM events;
RESET search_path;
CREATE VIEW public.stale_default_system_relation AS SELECT oid FROM pg_class;

SET search_path TO public, pg_catalog;
CREATE VIEW public.application_relation_ids AS SELECT oid FROM pg_class;
RESET search_path;
