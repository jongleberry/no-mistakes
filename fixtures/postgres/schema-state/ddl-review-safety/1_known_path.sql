CREATE TABLE public.review_policy_source (source_id integer);
CREATE TABLE public.review_policy_target (id integer);
CREATE TABLE public.review_policy_control (id integer);
ALTER TABLE public.review_policy_target ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.review_policy_control ENABLE ROW LEVEL SECURITY;
CREATE POLICY external_column ON public.review_policy_target USING
    (EXISTS (SELECT 1 FROM public.review_policy_source WHERE source_id > 0));
CREATE POLICY unchanged ON public.review_policy_control USING (id > 0);
ALTER TABLE public.review_policy_source RENAME COLUMN source_id TO renamed_id;
