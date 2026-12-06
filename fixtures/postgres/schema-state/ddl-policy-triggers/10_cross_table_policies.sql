CREATE TABLE policy_source (id integer, allowed boolean);
CREATE TABLE policy_other_source (id integer);
CREATE TABLE policy_guarded (id integer);
CREATE TABLE policy_unrelated (id integer);
CREATE POLICY dependent_policy ON policy_guarded USING (
  EXISTS (SELECT 1 FROM public.policy_source AS source WHERE source.allowed)
);
CREATE POLICY unrelated_policy ON policy_unrelated USING (
  EXISTS (SELECT 1 FROM public.policy_other_source)
);
ALTER TABLE policy_source DROP COLUMN allowed CASCADE;

CREATE TABLE policy_to_drop (id integer);
CREATE TABLE policy_after_drop (id integer);
CREATE POLICY depends_on_dropped_table ON policy_after_drop USING (
  EXISTS (SELECT 1 FROM policy_to_drop)
);
DROP TABLE policy_to_drop CASCADE;
