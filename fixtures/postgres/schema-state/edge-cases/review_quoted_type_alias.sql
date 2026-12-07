SET search_path = public;
CREATE TYPE public."integer" AS ENUM ('ready');
CREATE TABLE public.typed_values (quoted_alias "integer", keyword_alias integer);
CREATE VIEW public.quoted_type_view AS SELECT 'ready'::"integer" AS label;
DROP TYPE public."integer" CASCADE;
