CREATE FUNCTION public.f() RETURNS integer BEGIN ATOMIC
  SELECT begin + if + loop + CASE WHEN true THEN 1 ELSE 0 END FROM jobs;
END;
