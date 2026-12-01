CREATE FUNCTION public.echo_status(v public.job_status) RETURNS public.job_status
LANGUAGE sql AS 'SELECT v';

CREATE PROCEDURE public.set_priority(p public.job_priority)
LANGUAGE sql
BEGIN ATOMIC
  SELECT 1;
END;
