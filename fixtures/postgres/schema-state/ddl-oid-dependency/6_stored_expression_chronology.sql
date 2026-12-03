CREATE TABLE public.policy_history (id integer);
CREATE POLICY edited ON public.policy_history USING (true) WITH CHECK (true);
CREATE FUNCTION public.policy_guard() RETURNS boolean LANGUAGE sql RETURN true;
ALTER POLICY edited ON public.policy_history WITH CHECK (public.policy_guard());
CREATE POLICY kept ON public.policy_history USING (true);

CREATE FUNCTION public.generated_value() RETURNS integer LANGUAGE sql IMMUTABLE RETURN 42;
CREATE TABLE public.generated_source (id integer, value integer GENERATED ALWAYS AS (public.generated_value()) STORED);
CREATE TABLE public.generated_copy (LIKE public.generated_source INCLUDING GENERATED);
CREATE TABLE public.generated_child () INHERITS (public.generated_source);

DROP FUNCTION public.policy_guard() CASCADE;
DROP FUNCTION public.generated_value() CASCADE;
