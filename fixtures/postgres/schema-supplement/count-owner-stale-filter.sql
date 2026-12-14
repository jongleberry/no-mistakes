CREATE TABLE public.projects (
  id integer PRIMARY KEY,
  task_count integer NOT NULL DEFAULT 0
);

CREATE TABLE public.tasks (
  id integer PRIMARY KEY,
  project_id integer NOT NULL REFERENCES public.projects (id)
);

CREATE FUNCTION public.count_task() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  UPDATE public.projects SET task_count = task_count + 1 WHERE id = NEW.project_id;
  RETURN NEW;
END;
$$;

CREATE TRIGGER count_task_trigger
  AFTER INSERT ON public.tasks
  FOR EACH ROW EXECUTE FUNCTION public.count_task();

CREATE VIEW public.filtered_project_counts AS
SELECT project_id, count(*) AS total
FROM public.tasks
WHERE project_id > 0
GROUP BY project_id;
ALTER VIEW public.filtered_project_counts RENAME COLUMN project_id TO grouped_project_id;

CREATE VIEW public.unfiltered_project_counts AS
SELECT project_id, count(*) AS total
FROM public.tasks
GROUP BY project_id;
ALTER VIEW public.unfiltered_project_counts RENAME COLUMN project_id TO grouped_project_id;
