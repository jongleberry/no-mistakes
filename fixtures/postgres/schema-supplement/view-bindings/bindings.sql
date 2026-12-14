SET search_path TO audit, other, public;
CREATE TABLE archive.jobs (a job_status, b job_status);
CREATE TABLE archive.history (b job_status);
RESET search_path;
CREATE VIEW public.direct AS SELECT a, b FROM archive.jobs;
CREATE VIEW public.aliased AS SELECT a AS x, b AS y FROM archive.jobs;
CREATE VIEW public.nested AS WITH j AS (SELECT a, b FROM archive.jobs) SELECT a, b FROM j;
CREATE VIEW public.independent AS SELECT jobs.a, history.b FROM archive.jobs CROSS JOIN archive.history;
CREATE VIEW public.matching AS SELECT a, b FROM archive.jobs;
