CREATE TABLE public.view_cascade_source (id integer);
CREATE VIEW public.removed_view AS SELECT id FROM public.view_cascade_source;
CREATE TABLE public.view_default (relation_id regclass DEFAULT regclass 'public.removed_view');
DROP TABLE public.view_cascade_source CASCADE;

-- The baseline supplies public.key_for(bigint) and public.allowed(text).
CREATE TABLE public.old_index_scope (id integer);
CREATE INDEX old_bound_idx ON public.old_index_scope (public.key_for(id));
CREATE FUNCTION public.key_for(integer) RETURNS integer IMMUTABLE LANGUAGE SQL RETURN 1;
CREATE TABLE public.new_index_scope (id integer);
CREATE INDEX new_bound_idx ON public.new_index_scope (public.key_for(id));
DROP FUNCTION public.key_for(integer) CASCADE;

CREATE TABLE public.policy_outer (id integer);
CREATE TABLE public.policy_inner (id text);
CREATE FUNCTION public.allowed(integer) RETURNS boolean LANGUAGE SQL RETURN true;
CREATE POLICY scoped_filter ON public.policy_outer USING (
    EXISTS (SELECT 1 FROM public.policy_inner WHERE public.allowed(id))
);
DROP FUNCTION public.allowed(integer) CASCADE;

CREATE FUNCTION public.unknown_partition_bucket(integer) RETURNS integer IMMUTABLE LANGUAGE SQL RETURN $1;
CREATE TABLE public.maybe_removed_parent (id integer) PARTITION BY RANGE (unknown_partition_bucket(id));
CREATE TABLE public.maybe_removed_leaf PARTITION OF public.maybe_removed_parent FOR VALUES FROM (0) TO (10);
DROP FUNCTION public.unknown_partition_bucket(integer) CASCADE;
