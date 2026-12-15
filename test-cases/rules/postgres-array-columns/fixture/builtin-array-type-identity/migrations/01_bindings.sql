CREATE TABLE public.glyph_drafts (
    builtin_ids pg_catalog._uuid,
    labels text[],
    converted_ids integer[]
);

ALTER TABLE public.glyph_drafts
    ALTER COLUMN converted_ids TYPE pg_catalog._uuid USING NULL::uuid[];

CREATE TABLE public.glyph_bare (ids _uuid);
DROP TYPE IF EXISTS public._uuid CASCADE;
DROP TYPE IF EXISTS public.uuid CASCADE;
CREATE TYPE public.uuid AS ENUM ('ink', 'chalk');

CREATE TABLE public.glyph_styles (
    builtin_ids pg_catalog._uuid,
    enum_values public.uuid[]
);

CREATE TABLE public.glyph_parent (ids uuid[]);
CREATE TABLE public.glyph_child (ids pg_catalog._uuid) INHERITS (public.glyph_parent);

CREATE TABLE public.add_parent ();
CREATE TABLE public.add_child (ids pg_catalog._uuid[]) INHERITS (public.add_parent);
ALTER TABLE public.add_parent ADD COLUMN ids uuid[];

SET search_path = pg_temp, pg_catalog, public;
CREATE TABLE public.temp_parent (ids _uuid);
CREATE TABLE public.temp_child (ids _uuid) INHERITS (public.temp_parent);
