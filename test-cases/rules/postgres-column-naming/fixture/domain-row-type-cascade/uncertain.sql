CREATE SCHEMA first_space;
CREATE SCHEMA later_space;
CREATE TABLE first_space.forms (id integer);
CREATE TABLE later_space._forms (id integer);
SET search_path TO first_space, later_space;
CREATE DOMAIN public.form_choice AS _forms;
CREATE TABLE public.samples ("unresolvedValue" public.form_choice);
CREATE TABLE public.markers ("knownValue" integer);
DROP TABLE later_space._forms CASCADE;
