CREATE TABLE public.comments_target (id integer, label text);
COMMENT ON TABLE public.comments_target IS 'table comment';
COMMENT ON COLUMN public.comments_target.label IS 'local column';
COMMENT ON SCHEMA public IS 'outside relation comments';
CREATE POLICY removable ON public.comments_target USING (id >= 0);
ALTER POLICY removable ON public.comments_target USING (id > 0);
CREATE POLICY retained ON public.comments_target USING (id < 100);
DROP POLICY removable ON public.comments_target;
CREATE FUNCTION public.comment_fixture_notify() RETURNS trigger LANGUAGE plpgsql
AS 'BEGIN RETURN NEW; END';
CREATE TRIGGER removable AFTER INSERT ON public.comments_target
    FOR EACH ROW EXECUTE FUNCTION public.comment_fixture_notify();
CREATE TRIGGER retained AFTER UPDATE ON public.comments_target
    FOR EACH ROW EXECUTE FUNCTION public.comment_fixture_notify();
DROP TRIGGER removable ON public.comments_target;
