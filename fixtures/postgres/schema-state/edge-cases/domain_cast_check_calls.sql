CREATE DOMAIN public.item_id AS integer;
CREATE TYPE public.token AS ENUM ('sample');
CREATE FUNCTION public.to_label(public.token) RETURNS text LANGUAGE sql AS 'SELECT $1::varchar';
CREATE CAST (public.token AS text) WITH FUNCTION public.to_label(public.token);
CREATE FUNCTION public.normalize(text) RETURNS text LANGUAGE sql AS 'SELECT $1';
CREATE FUNCTION public.length(public.token) RETURNS integer LANGUAGE sql AS 'SELECT 1';
CREATE TABLE public.labels (label pg_catalog.text, code public.token);
INSERT INTO public.labels VALUES ('sample', 'sample');

CREATE SCHEMA direct;
SET search_path TO direct, public;
ALTER TABLE public.labels ADD CHECK (pg_catalog.length(label) > 0);
CREATE TABLE public.direct_cast (id integer CHECK (id::item_id > 0));

CREATE SCHEMA nested;
SET search_path TO nested, public;
ALTER TABLE public.labels ADD CHECK (
    pg_catalog.length(public.normalize(label)::pg_catalog.text) > 0
);
CREATE TABLE public.nested_cast (id integer CHECK (id::item_id > 0));

CREATE SCHEMA converted;
SET search_path TO converted, public;
ALTER TABLE public.labels ADD CONSTRAINT conversion
    CHECK (pg_catalog.length(code::pg_catalog.text) > 0) NOT VALID;
ALTER TABLE public.labels VALIDATE CONSTRAINT conversion;
CREATE TABLE public.converted_cast (id integer CHECK (id::item_id > 0));

CREATE SCHEMA overloaded;
SET search_path TO overloaded, public;
ALTER TABLE public.labels ADD CHECK (length(code) > 0);
CREATE TABLE public.overloaded_cast (id integer CHECK (id::item_id > 0));

CREATE SCHEMA sibling;
SET search_path TO sibling, public;
ALTER TABLE public.labels ADD CONSTRAINT sibling_call
    CHECK (pg_catalog.length(label) > 0 AND public.normalize(label) IS NOT NULL) NOT VALID;
ALTER TABLE public.labels VALIDATE CONSTRAINT sibling_call;
CREATE TABLE public.sibling_cast (id integer CHECK (id::item_id > 0));

CREATE TABLE public.parents (label text);
CREATE TABLE public.children () INHERITS (public.parents);
INSERT INTO public.children VALUES ('sample');
ALTER TABLE public.parents ADD CONSTRAINT inherited_length
    CHECK (pg_catalog.length(label::pg_catalog.text) > 0) NOT VALID;
CREATE SCHEMA inherited;
SET search_path TO inherited, public;
ALTER TABLE public.parents VALIDATE CONSTRAINT inherited_length;
CREATE TABLE public.inherited_cast (id integer CHECK (id::item_id > 0));
