CREATE FUNCTION public.new_writer() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    INSERT INTO audit.job_log (id) VALUES (NEW.id);
    RETURN NEW;
END;
$$;
CREATE TRIGGER new_writer AFTER INSERT ON public.jobs
    FOR EACH ROW EXECUTE FUNCTION public.new_writer();
