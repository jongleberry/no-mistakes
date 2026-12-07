CREATE TABLE public.parent (id integer);
CREATE TABLE public.child () INHERITS (public.parent);
CREATE TABLE public.other (id integer);
ROLLBACK;
CREATE INDEX child_idx ON public.child (id);
CREATE INDEX other_idx ON public.other (id);
