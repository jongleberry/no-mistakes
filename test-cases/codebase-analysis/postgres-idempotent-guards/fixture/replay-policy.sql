CREATE TYPE public.status AS ENUM ('ready', 'pending');
CREATE TABLE public.items (id integer);
CREATE POLICY ready ON public.items USING ((CASE WHEN id = 0 THEN 'ready'::public.status ELSE 'pending'::public.status END) = 'ready'::public.status);
CREATE TABLE public.control (id integer PRIMARY KEY);
SET search_path TO "$user", public;
DROP TYPE status CASCADE;
DROP TYPE IF EXISTS public.retired_status CASCADE;
