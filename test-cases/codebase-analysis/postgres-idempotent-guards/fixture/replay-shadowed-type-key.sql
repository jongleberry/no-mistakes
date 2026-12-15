CREATE TYPE public.status AS ENUM ('ready');
CREATE DOMAIN public.status_domain AS public.status;
CREATE TABLE public.items (id integer, code public.status PRIMARY KEY);
CREATE TABLE public.details (code public.status_domain PRIMARY KEY);
CREATE TABLE public.control (id integer PRIMARY KEY);
SET search_path TO "$user", public;
DROP TYPE status CASCADE;
ALTER TABLE public.items ADD COLUMN IF NOT EXISTS code integer;
