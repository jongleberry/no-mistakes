CREATE SCHEMA extensions;
CREATE TABLE public.jobs (active boolean);
CREATE FUNCTION extensions.is_active(value integer, enabled boolean DEFAULT true)
RETURNS boolean LANGUAGE SQL IMMUTABLE RETURN value > 0 AND enabled;
