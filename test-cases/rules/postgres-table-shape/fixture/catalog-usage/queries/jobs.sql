INSERT INTO public.jobs (id, audit_note, view_read, function_read, audit_join)
VALUES (1, 'created', 'view', 'routine', 1);
UPDATE jobs SET audit_note = 'claimed' WHERE id = 1 RETURNING id;
SELECT ARRAY['queued']::job_state[] FROM jobs JOIN job_links USING (audit_join);
CREATE FUNCTION call_format() RETURNS text LANGUAGE sql
AS $$ SELECT public.format_job(id) FROM jobs $$;
SELECT count(*) FROM jobs;
SELECT 1 FROM public.live_rows();
