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

CREATE DOMAIN public.checked AS text CHECK (public.normalize(VALUE) IS NOT NULL);
CREATE SCHEMA cast_effect;
SET search_path TO cast_effect, public;
ALTER TABLE public.labels ADD CHECK (
    pg_catalog.length(label) > 0 AND label::public.checked IS NOT NULL
);
CREATE TABLE public.sibling_domain_cast (id integer CHECK (id::item_id > 0));

CREATE SCHEMA custom;
CREATE TABLE custom.text (value integer);
CREATE FUNCTION custom.render(custom.text) RETURNS pg_catalog.text LANGUAGE sql AS 'SELECT 1::pg_catalog.text';
CREATE CAST (custom.text AS pg_catalog.text) WITH FUNCTION custom.render(custom.text);
SET search_path TO custom, pg_catalog, public;
CREATE TABLE public.tokens (label text);
ALTER TABLE public.tokens ADD CONSTRAINT token_length
    CHECK (pg_catalog.length(label::pg_catalog.text) > 0) NOT VALID;
CREATE SCHEMA row_effect;
SET search_path TO row_effect, public;
ALTER TABLE public.tokens VALIDATE CONSTRAINT token_length;
CREATE TABLE public.row_cast (id integer CHECK (id::item_id > 0));

CREATE TABLE public.retyped (label text);
CREATE SCHEMA changed;
SET search_path TO changed, public;
ALTER TABLE public.retyped
    ADD CHECK (pg_catalog.length(label::pg_catalog.text) > 0),
    ALTER COLUMN label TYPE public.token USING 'sample'::public.token;
CREATE TABLE public.changed_cast (id integer CHECK (id::item_id > 0));

CREATE SCHEMA inline_text;
SET search_path TO inline_text, public;
ALTER TABLE public.retyped ADD COLUMN title text
    CHECK (((pg_catalog.length(((title)::pg_catalog.text))) > (0)));
CREATE TABLE public.inline_text_cast (id integer CHECK (id::item_id > 0));

SET search_path TO custom, pg_catalog, public;
ALTER TABLE public.labels ADD CONSTRAINT possible_operator
    CHECK (pg_catalog.length(label) > 0) NOT VALID;
CREATE SCHEMA operator_effect;
SET search_path TO operator_effect, public;
ALTER TABLE public.labels VALIDATE CONSTRAINT possible_operator;
CREATE TABLE public.operator_cast (id integer CHECK (id::item_id > 0));

CREATE SCHEMA unknown_effect;
SET search_path TO public;
SELECT pg_catalog.set_config('search_path', 'custom' || ', pg_catalog, public', false);
ALTER TABLE public.labels ADD CHECK (pg_catalog.length(label) > 0);
SET search_path TO unknown_effect, public;
CREATE TABLE public.unknown_cast (id integer CHECK (id::item_id > 0));
