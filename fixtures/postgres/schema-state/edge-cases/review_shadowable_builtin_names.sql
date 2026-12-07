CREATE SCHEMA builtin_shadow;
CREATE TYPE builtin_shadow.text AS ENUM ('x');
CREATE TYPE builtin_shadow.timestamptz AS ENUM ('x');
CREATE TYPE builtin_shadow.varbit AS ENUM ('x');
CREATE TABLE public.unknown_alter_target (id integer);

SET search_path = builtin_shadow, pg_catalog;
CREATE TABLE public.known_type_path (
    hidden_text text,
    hidden_temporal timestamptz,
    hidden_bit varbit,
    syntax_type integer,
    catalog_type pg_catalog.text,
    qualified_alias pg_catalog.timestamptz,
    temporal_syntax timestamp with time zone,
    bit_syntax bit varying
);
SELECT pg_catalog.set_config('search_path', 'public' || ',pg_catalog', false);
CREATE TABLE public.unknown_type_path (value text);
ALTER TABLE public.unknown_alter_target ADD COLUMN unknown_column varbit;
ALTER TABLE public.unknown_alter_target ALTER COLUMN id TYPE text;
CREATE TABLE public.independent_type_path (
    value pg_catalog.text,
    qualified_alias pg_catalog.timestamptz,
    temporal_syntax timestamp with time zone,
    bit_syntax bit varying
);
RESET search_path;
DROP TYPE builtin_shadow.text CASCADE;
DROP TYPE builtin_shadow.timestamptz CASCADE;
DROP TYPE builtin_shadow.varbit CASCADE;
