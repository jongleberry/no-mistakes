CREATE SCHEMA audit;
CREATE TABLE audit.job_log (id uuid);
CREATE TABLE public.jobs (id uuid);
CREATE TRIGGER audit_write AFTER INSERT ON public.jobs
    FOR EACH ROW EXECUTE FUNCTION public.audit_write();
