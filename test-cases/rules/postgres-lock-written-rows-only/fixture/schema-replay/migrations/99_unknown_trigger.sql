CREATE TRIGGER external_touch BEFORE UPDATE ON public.subscriptions
FOR EACH ROW EXECUTE FUNCTION external_touch_function();
