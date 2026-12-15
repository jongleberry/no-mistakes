ALTER VIEW sv1 RENAME TO sw;
ALTER VIEW br RENAME TO bw;
ALTER VIEW public.av SET SCHEMA archive;
ALTER VIEW missing_r RENAME TO missing_d;
SET search_path TO pg_temp;
ALTER VIEW pgt SET SCHEMA archive;
RESET search_path;
ALTER VIEW IF EXISTS public.sv_miss SET SCHEMA archive;
ALTER VIEW IF EXISTS missing_r RENAME TO missing_d;