CREATE SCHEMA audit;
CREATE TABLE public.jobs (id uuid);
CREATE TABLE public.job_log (id uuid);

CREATE FUNCTION audit.external_touch() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    RETURN NEW;
END;
$$;

CREATE FUNCTION public.new_writer() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    INSERT INTO public.job_log (id) VALUES (NEW.id);
    RETURN NEW;
END;
$$;

CREATE TRIGGER external_touch AFTER INSERT ON public.jobs
    FOR EACH ROW EXECUTE FUNCTION audit.external_touch();
CREATE TRIGGER new_writer AFTER INSERT ON public.jobs
    FOR EACH ROW EXECUTE FUNCTION public.new_writer();
