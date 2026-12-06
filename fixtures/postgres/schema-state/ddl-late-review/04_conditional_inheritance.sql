CREATE TABLE public.conditional_parent (id integer);
CREATE TABLE public.conditional_child () INHERITS (public.conditional_parent);
CREATE TABLE public.only_parent (id integer);
CREATE TABLE public.only_child () INHERITS (public.only_parent);
CREATE TABLE public.conditional_observer (id integer);

DO $do$
BEGIN
    IF current_setting('application_name') = 'add_fields' THEN
        EXECUTE 'ALTER TABLE public.conditional_parent ADD COLUMN extra integer UNIQUE';
        EXECUTE 'ALTER TABLE ONLY public.only_parent ADD CONSTRAINT id_positive CHECK (id > 0) NO INHERIT';
    END IF;
END;
$do$;
