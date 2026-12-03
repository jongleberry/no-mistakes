CREATE TABLE public.erased_parent (id integer PRIMARY KEY, retained text);
CREATE TABLE public.erased_child () INHERITS (public.erased_parent);
CREATE TABLE public.erased_consumer (parent_id integer REFERENCES public.erased_parent(id));
CREATE TABLE public.validation_root (id integer);
CREATE TABLE public.validation_child () INHERITS (public.validation_root);
ALTER TABLE public.validation_root ADD CONSTRAINT positive_id CHECK (id > 0) NOT VALID;
CREATE TABLE public.erasure_observer (stable text);

DO $do$
BEGIN
    IF current_setting('application_name') = 'change_fields' THEN
        EXECUTE 'ALTER TABLE IF EXISTS public.historically_absent ADD COLUMN extra text';
        EXECUTE 'ALTER TABLE public.erased_parent DROP COLUMN id CASCADE';
        EXECUTE 'ALTER TABLE public.validation_root VALIDATE CONSTRAINT positive_id';
        EXECUTE 'ALTER TABLE public.validation_root ALTER COLUMN id SET NOT NULL';
    END IF;
END;
$do$;
