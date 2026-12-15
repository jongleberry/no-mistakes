CREATE TABLE public.base (active boolean);
CREATE TABLE public.src (active boolean);
CREATE TABLE public.parent (flag integer);
CREATE TABLE public.child () INHERITS (public.parent);
CREATE TABLE public.items (old_flag boolean);
