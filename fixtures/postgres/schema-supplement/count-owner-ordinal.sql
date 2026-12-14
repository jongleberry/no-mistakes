CREATE TABLE public.projects (
  id integer PRIMARY KEY,
  task_count integer NOT NULL DEFAULT 0
);

CREATE TABLE public.tasks (
  id integer PRIMARY KEY,
  project_id integer NOT NULL REFERENCES public.projects (id)
);

CREATE VIEW public.ordinal_project_counts AS
SELECT project_id, pg_catalog.count(*) AS total
FROM public.tasks
GROUP BY 1;

ALTER TABLE public.tasks RENAME COLUMN project_id TO owner_project_id;

CREATE FUNCTION public.count_task() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  UPDATE public.projects SET task_count = task_count + 1 WHERE id = NEW.owner_project_id;
  RETURN NEW;
END;
$$;

CREATE TRIGGER count_task_trigger
  AFTER INSERT ON public.tasks
  FOR EACH ROW EXECUTE FUNCTION public.count_task();
