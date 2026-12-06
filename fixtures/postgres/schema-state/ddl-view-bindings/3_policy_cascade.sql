CREATE TABLE public.policy_source (id integer);
CREATE VIEW public.policy_source_view AS SELECT id FROM public.policy_source;
CREATE TABLE public.policy_target (id integer);
CREATE POLICY source_check ON public.policy_target USING (
  EXISTS (SELECT 1 FROM public.policy_source_view)
);
DROP TABLE public.policy_source CASCADE;
