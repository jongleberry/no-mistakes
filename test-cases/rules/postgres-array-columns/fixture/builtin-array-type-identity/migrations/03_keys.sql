CREATE TABLE public.glyph_keys (id pg_catalog._int4 PRIMARY KEY);
CREATE TABLE public.glyph_rekey (id integer[] PRIMARY KEY);
ALTER TABLE public.glyph_rekey ALTER COLUMN id TYPE pg_catalog._int4;
CREATE TABLE public.glyph_other_keys (id uuid[] PRIMARY KEY);
