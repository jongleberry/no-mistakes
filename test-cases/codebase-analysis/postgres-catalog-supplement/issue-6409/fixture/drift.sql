CREATE SCHEMA archive;
CREATE DOMAIN archive.label_code AS text;
CREATE DOMAIN public.label_code AS text;
SET search_path TO archive, public;
CREATE TABLE public.samples (
    label label_code,
    labels public.label_code
);
