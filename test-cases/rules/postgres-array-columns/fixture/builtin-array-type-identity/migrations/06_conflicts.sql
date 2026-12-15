CREATE TYPE public.uuid AS ENUM ('ink');
CREATE TABLE public.glyph_parent (ids uuid[]);
CREATE TABLE public.length_parent (labels varchar(4)[]);
CREATE TABLE public.length_child (labels pg_catalog._varchar(5)) INHERITS (public.length_parent);
CREATE TABLE public.shadow_child (ids public.uuid[]) INHERITS (public.glyph_parent);
