CREATE TYPE public.view_output_status AS ENUM ('active', 'disabled');
CREATE TABLE public.view_output_source (status public.view_output_status, active boolean);
CREATE MATERIALIZED VIEW public.enum_output AS
WITH input AS (SELECT status, active FROM public.view_output_source)
SELECT status, count(*) FILTER (WHERE active) AS total FROM input GROUP BY status;
CREATE VIEW public.enum_output_child AS SELECT total FROM public.enum_output;
