INSERT INTO public.jobs (id, audit_note, view_read, function_read)
VALUES (1, 'created', 'view', 'routine');
UPDATE jobs SET audit_note = 'claimed' WHERE id = 1 RETURNING id;
SELECT public.format_job(id), 'queued'::job_state FROM jobs;
