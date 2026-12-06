CREATE TYPE public.conditional_enum_cascade AS ENUM ('active');
CREATE FUNCTION public.conditional_enum_ref(public.conditional_enum_cascade) RETURNS boolean
LANGUAGE SQL RETURN true;
CREATE VIEW public.conditional_enum_view AS
SELECT 'active'::public.conditional_enum_cascade AS label;
CREATE VIEW public.conditional_enum_view_child AS
SELECT label FROM public.conditional_enum_view;
CREATE VIEW public.conditional_enum_unrelated AS SELECT 1 AS value;

DO $$
BEGIN
    IF current_setting('app.ddl_enabled', true) = 'on' THEN
        EXECUTE 'DROP TYPE public.conditional_enum_cascade CASCADE';
    END IF;
END
$$;
