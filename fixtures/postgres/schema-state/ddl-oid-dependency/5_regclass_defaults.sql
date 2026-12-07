CREATE TABLE public.late_oid_target (id integer);
CREATE TABLE public.late_oid_other (id integer);
CREATE TABLE public.late_implicit_oid (value regclass DEFAULT 'public.late_oid_target');
CREATE TABLE public.late_function_oid (value regclass DEFAULT pg_catalog.regclass('public.late_oid_target'));
CREATE TABLE public.late_control_oid (value regclass DEFAULT pg_catalog.regclass('public.late_oid_other'));
CREATE TABLE public.late_control_text (value text DEFAULT 'public.late_oid_target');
DROP TABLE public.late_oid_target CASCADE;
