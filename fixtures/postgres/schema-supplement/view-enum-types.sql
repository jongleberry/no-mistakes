CREATE SCHEMA audit;
CREATE TABLE audit.events (id integer);
CREATE TYPE public.row_state AS ENUM ('active');
CREATE TYPE public.text AS ENUM ('active');
CREATE TYPE public."bigint" AS ENUM ('active');
CREATE TABLE public.widgets (id integer, status public.row_state, states public.row_state[], label public.text, magnitude public."bigint");
CREATE VIEW public.widget_states AS SELECT status, states, label, magnitude, id::bigint AS number FROM public.widgets;
CREATE VIEW public.grouped_widgets AS SELECT id FROM public.widgets GROUP BY id;
ALTER VIEW public.grouped_widgets RENAME COLUMN id TO widget_id;
