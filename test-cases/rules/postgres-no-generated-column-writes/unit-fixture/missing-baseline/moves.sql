CREATE TABLE app.x (id int, g int GENERATED ALWAYS AS (id + 1) STORED);
CREATE TABLE public.x (other int);
CREATE TABLE public.y (id int);
SET search_path TO app, public;
ALTER TABLE IF EXISTS x SET SCHEMA app;
ALTER TABLE IF EXISTS y SET SCHEMA archive;
ALTER TABLE IF EXISTS public.x SET SCHEMA app;
ALTER TABLE IF EXISTS absent SET SCHEMA archive;
