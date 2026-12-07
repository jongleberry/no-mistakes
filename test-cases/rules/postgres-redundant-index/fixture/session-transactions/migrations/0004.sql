ALTER TABLE public.parent DROP COLUMN id;
ALTER TABLE public.child ADD COLUMN id integer;
CREATE INDEX child_idx ON public.child (id);
CREATE INDEX IF NOT EXISTS other_idx ON public.other (id);
