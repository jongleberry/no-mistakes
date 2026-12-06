CREATE TABLE public.rename_dependency (id integer);
CREATE TABLE public.explicit_relation_pointer (
    target regclass DEFAULT 'public.rename_dependency'::regclass
);
CREATE TABLE public.implicit_relation_pointer (
    target regclass DEFAULT 'public.rename_dependency'
);
CREATE TABLE public.text_relation_pointer (
    target text DEFAULT 'public.rename_dependency'
);

CREATE TABLE public.index_dependency (id integer PRIMARY KEY);
CREATE INDEX owned_expression_idx ON public.index_dependency (id);
CREATE TABLE public.index_reference (
    target regclass DEFAULT 'public.owned_expression_idx'::regclass
);
CREATE TABLE public.key_index_reference (
    target regclass DEFAULT 'public.index_dependency_pkey'::regclass
);
CREATE TABLE public.index_text_reference (
    target text DEFAULT 'public.owned_expression_idx'
);

CREATE FUNCTION public.rename_body() RETURNS integer LANGUAGE sql
BEGIN ATOMIC
    SELECT id FROM public.rename_dependency;
END;
CREATE FUNCTION public.runtime_body() RETURNS integer LANGUAGE sql
AS $$ SELECT id FROM public.rename_dependency $$;
CREATE FUNCTION public.unaffected_body() RETURNS integer LANGUAGE sql RETURN 0;
