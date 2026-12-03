CREATE SCHEMA IF NOT EXISTS audit;
SET search_path TO audit;
CREATE TABLE mutation_items (id text PRIMARY KEY, derived text GENERATED ALWAYS AS (lower(id)) STORED);
CREATE TABLE public.mutation_items (id text PRIMARY KEY, derived text);
SET search_path TO public;
ALTER TABLE mutation_items DROP COLUMN derived;
ALTER TABLE mutation_items ADD COLUMN public_derived text GENERATED ALWAYS AS (lower(id)) STORED;
SELECT * FROM public.mutation_items WHERE public_derived = 'value';
DROP TABLE mutation_items;
SELECT * FROM audit.mutation_items WHERE derived = 'value';

SET search_path TO pg_temp;
CREATE TABLE implicit_shadow (id text PRIMARY KEY, temporary_derived text GENERATED ALWAYS AS (lower(id)) STORED);
CREATE TABLE public.implicit_shadow (id text PRIMARY KEY, permanent_derived text);
SELECT * FROM implicit_shadow WHERE temporary_derived = 'value';
SELECT * FROM public.implicit_shadow WHERE permanent_derived = 'value';
