CREATE OR REPLACE FUNCTION public.rename_body() RETURNS integer LANGUAGE sql
BEGIN ATOMIC
    SELECT id FROM public.renamed_dependency;
END;
