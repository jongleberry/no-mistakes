CREATE SCHEMA app;
CREATE SCHEMA legacy;
CREATE DOMAIN legacy.quantity AS integer;
SET search_path TO app, public;
-- The selected migrations omit app.quantity.
CREATE VIEW public.app_quantity AS SELECT NULL::quantity AS value;
SET search_path TO "$user", public;
CREATE VIEW public.role_quantity AS SELECT NULL::quantity AS value;
SET search_path TO legacy, public;
CREATE VIEW public.legacy_quantities AS SELECT NULL::_quantity AS value;
DO $$
BEGIN
    IF current_setting('app.drop_quantity', true) = 'on' THEN
        EXECUTE 'DROP DOMAIN legacy.quantity CASCADE';
    END IF;
END;
$$;
