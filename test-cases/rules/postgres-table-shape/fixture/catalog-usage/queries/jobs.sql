INSERT INTO public.jobs (id, audit_note, view_read, function_read, audit_join)
VALUES (1, 'created', 'view', 'routine', 1);
UPDATE jobs SET audit_note = 'claimed' WHERE id = 1 RETURNING id;
SELECT ARRAY['queued']::job_state[] FROM jobs JOIN job_links USING (audit_join);
CREATE FUNCTION call_format() RETURNS text LANGUAGE sql
AS $$ SELECT public.format_job(id) FROM jobs $$;
SELECT count(*) FROM jobs;
SELECT 1 FROM public.live_rows();
COPY (SELECT copy_read FROM jobs) TO STDOUT;
SELECT external.retired_name();
CREATE FUNCTION set_audit() RETURNS void LANGUAGE sql
AS $$ UPDATE jobs SET routine_audit = 'claimed' WHERE id = 1 $$;
COPY jobs (copy_export) TO STDOUT;
COPY jobs (copy_import) FROM '/tmp/catalog-usage.csv';
UPDATE jobs SET composed.field = 'claimed' WHERE id = 1;
TRUNCATE public.cached_jobs;
SELECT 1 FROM job_links AS id;
LOCK TABLE public.locked_jobs IN SHARE MODE;
SELECT j.id FROM jobs AS j CROSS JOIN job_links AS id;
INSERT INTO jobs (id) VALUES (1) ON CONFLICT ((public.conflict_key(id::text))) DO NOTHING;
