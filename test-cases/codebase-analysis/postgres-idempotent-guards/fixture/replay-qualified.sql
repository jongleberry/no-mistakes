CREATE VIEW public.v AS SELECT 1 AS id;
SET search_path TO "$user", public;
ALTER VIEW public.v RENAME TO moved;
CREATE TABLE IF NOT EXISTS public.v (id integer);
CREATE TABLE IF NOT EXISTS public.moved (id integer);
CREATE TABLE public.control (id integer PRIMARY KEY);
