COPY public.notes (body) FROM STDIN;
DO $$ BEGIN DROP INDEX public.notes_body_idx; END $$;
\.
CREATE INDEX IF NOT EXISTS notes_body_idx ON public.notes (body);
