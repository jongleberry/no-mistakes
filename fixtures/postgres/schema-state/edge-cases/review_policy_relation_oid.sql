CREATE TABLE public.oid_policy_source (id integer);
CREATE TABLE public.oid_policy_survivor (id integer);
CREATE TABLE public.oid_policy_control (id integer);
CREATE POLICY stored_oid ON public.oid_policy_survivor
    USING ('public.oid_policy_source'::regclass::oid > id::oid);
CREATE POLICY different_oid ON public.oid_policy_control
    USING ('public.oid_policy_control'::regclass::oid > id::oid);
DROP TABLE public.oid_policy_source CASCADE;
