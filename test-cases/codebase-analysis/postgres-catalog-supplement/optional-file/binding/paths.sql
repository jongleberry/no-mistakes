CREATE TABLE public.lamps (active boolean);
CREATE TABLE audit.lamps (active integer);
SET search_path TO audit;
SELECT COUNT(active) FROM lamps;
SELECT COUNT(l.active) FROM public.lamps AS l;
SET search_path TO public;
SELECT COUNT(active) FROM lamps;
