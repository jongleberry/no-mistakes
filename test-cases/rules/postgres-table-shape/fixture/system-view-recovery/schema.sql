CREATE TABLE public.accounts (name text);
SET search_path TO public;
CREATE VIEW public.setting_names AS SELECT name FROM pg_settings;
