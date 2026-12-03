CREATE SCHEMA source_for_copy;
CREATE TABLE source_for_copy.template (id integer);
SET search_path TO source_for_copy, public;
SELECT pg_catalog.set_config('search_path', current_setting('search_path'), false);
CREATE TABLE public.qualified_after_setting (LIKE source_for_copy.template);
CREATE TABLE public.bare_after_setting (LIKE template);
