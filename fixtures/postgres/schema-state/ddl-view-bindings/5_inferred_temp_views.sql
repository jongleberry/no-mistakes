CREATE TABLE public.session_source (persistent_id integer);
CREATE TEMP TABLE session_source (session_id integer);
CREATE VIEW inferred_temporary AS SELECT session_id FROM session_source;
CREATE VIEW inferred_twice AS SELECT session_id FROM inferred_temporary;
CREATE VIEW durable_view AS SELECT persistent_id FROM public.session_source;
