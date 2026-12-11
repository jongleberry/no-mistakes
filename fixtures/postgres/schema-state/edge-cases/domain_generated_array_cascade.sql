CREATE DOMAIN public.amount AS integer;
CREATE TABLE public.direct_aliases (items public._amount);
DROP TYPE public.amount CASCADE;

CREATE TYPE public.status AS ENUM ('open');
CREATE DOMAIN public.status_code AS public.status;
CREATE TABLE public.transitive_aliases (items public._status_code);
CREATE TABLE public.independent (id uuid);
DROP TYPE public.status CASCADE;

CREATE DOMAIN public.text AS pg_catalog.text;
CREATE TABLE public.builtin_array (items _text);
SET search_path TO public, pg_catalog;
CREATE TABLE public.shadowed_array (items _text);
SET search_path TO pg_catalog, public;
DROP TYPE public.text CASCADE;
