CREATE SCHEMA custom_type_path;
CREATE TYPE custom_type_path.mood AS ENUM ('ready');
CREATE TYPE custom_type_path."numeric(10,2)" AS ENUM ('named');

CREATE TYPE custom_type_path.timestamptz AS ENUM ('shadowed');
CREATE TYPE custom_type_path.varbit AS ENUM ('shadowed');
CREATE TYPE custom_type_path."timestamp" AS ENUM ('shadowed');

SELECT pg_catalog.set_config('search_path', 'custom_type_' || 'path, pg_catalog', false);
CREATE TABLE public.unresolved_custom (state mood);
CREATE TABLE public.unresolved_quoted_custom (state "numeric(10,2)");
CREATE TABLE public.unresolved_temporal_alias (state timestamptz);
CREATE TABLE public.unresolved_bit_alias (state varbit);
CREATE TABLE public.unresolved_quoted_timestamp (state "timestamp");
