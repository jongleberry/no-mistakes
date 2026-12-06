CREATE FUNCTION public.typed_candidate(integer) RETURNS integer LANGUAGE sql RETURN $1;
CREATE FUNCTION public.untouched_candidate() RETURNS integer LANGUAGE sql RETURN 1;
CREATE TABLE public.typed_pointer (value regprocedure DEFAULT 'public.typed_candidate(integer)'::regprocedure);
CREATE TABLE public.null_pointer (value regprocedure DEFAULT NULL::regprocedure);
CREATE TABLE public.numeric_pointer (value regprocedure DEFAULT '0'::regprocedure);
CREATE TABLE public.known_survivor (value regprocedure DEFAULT 'public.untouched_candidate()'::regprocedure);
CREATE TABLE public.external_pointer (value regprocedure DEFAULT 'external_routines.report()'::regprocedure);
DROP FUNCTION public.typed_candidate(integer) CASCADE;
DROP FUNCTION IF EXISTS external_routines.report() CASCADE;
