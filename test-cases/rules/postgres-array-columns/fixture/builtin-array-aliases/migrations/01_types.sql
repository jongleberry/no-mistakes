CREATE TABLE public.glyph_samples (
    qualified_alias pg_catalog._uuid,
    bracket_form uuid[],
    bare_alias _uuid,
    bounded_alias pg_catalog._varchar(12),
    bounded_bracket varchar(12)[],
    timed_alias pg_catalog._timestamptz(3),
    precise_alias pg_catalog._numeric(9),
    scaled_alias pg_catalog._numeric(9,2),
    altered_alias integer
);

ALTER TABLE public.glyph_samples
    ALTER COLUMN altered_alias TYPE pg_catalog._int4 USING ARRAY[altered_alias];

CREATE SCHEMA glyph_archive;
CREATE DOMAIN glyph_archive._uuid AS text;
SET search_path = glyph_archive, pg_catalog, public;
CREATE TABLE public.archived_glyphs (
    scalar_override _uuid,
    possible_override _int4
);

RESET search_path;
CREATE TEMP TABLE _int4 (value integer);
CREATE TEMP TABLE int2 (value integer);
CREATE TABLE public.session_glyphs (
    local_record _int4,
    generated_record _int2
);

SET search_path = pg_catalog, pg_temp, public;
CREATE TABLE public.priority_glyphs (catalog_record _int4);
