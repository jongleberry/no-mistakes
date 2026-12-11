CREATE SCHEMA a;
CREATE SCHEMA b;
CREATE TYPE a.event AS ENUM ('open');
CREATE DOMAIN b._event AS text;

SET search_path TO a, b, public;
CREATE TABLE public.uses_earlier_array (id integer, events _event);
CREATE VIEW public.uses_earlier_array_view AS SELECT NULL::_event AS events;
CREATE TABLE public.uses_qualified_domain (id integer, events b._event);
SET search_path TO b, a, public;
CREATE TABLE public.uses_earlier_domain (id integer, events _event);

DROP DOMAIN b._event CASCADE;
