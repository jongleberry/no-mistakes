CREATE SCHEMA enum_models;
CREATE TYPE enum_models.mood AS ENUM ('ok');
CREATE TYPE public.mood AS ENUM ('different');
CREATE TABLE enum_cast_defaults (
  directly_dependent text DEFAULT ('ok'::enum_models.mood)::text,
  unrelated text DEFAULT ('different'::public.mood)::text,
  constant integer DEFAULT 8
);
SET search_path TO enum_models, public;
CREATE VIEW public.enum_cast_view AS SELECT 'ok'::mood AS status;
CREATE VIEW public.enum_cast_downstream AS SELECT status FROM public.enum_cast_view;
CREATE VIEW public.enum_cast_other AS SELECT 'different'::public.mood AS status;
CREATE TABLE public.enum_bare_dependency (status text DEFAULT ('ok'::mood)::text);

SET search_path TO public;
DROP TYPE enum_models.mood CASCADE;
