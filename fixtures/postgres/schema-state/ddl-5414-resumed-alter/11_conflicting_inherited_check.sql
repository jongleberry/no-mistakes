CREATE TABLE public.conflicting_check_parent (
    id integer,
    CONSTRAINT positive CHECK (id > 0)
);
CREATE TABLE public.conflicting_check_control () INHERITS (public.conflicting_check_parent);
-- PostgreSQL rejects the different local definition for the inherited name.
CREATE TABLE public.conflicting_check_child (
    CONSTRAINT positive CHECK (id > 10)
) INHERITS (public.conflicting_check_parent);
