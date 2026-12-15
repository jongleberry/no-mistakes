CREATE TABLE public.jobs (id integer PRIMARY KEY) PARTITION BY RANGE (id);
CREATE TABLE public.early PARTITION OF public.jobs FOR VALUES FROM (0) TO (100);
CREATE TABLE public.late PARTITION OF public.jobs DEFAULT;
CREATE TABLE public.both (a integer REFERENCES public.early(id), b integer REFERENCES public.late(id));
CREATE TABLE public.other (id integer PRIMARY KEY);
CREATE TABLE public.control (id integer REFERENCES public.other(id));
DO $$ BEGIN
  IF random() > 0.5 THEN
    ALTER TABLE public.jobs DROP CONSTRAINT jobs_pkey CASCADE;
  END IF;
END $$;
