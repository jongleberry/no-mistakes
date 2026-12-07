CREATE TABLE policy_rename_source (id integer);
CREATE TABLE policy_rename_target (id integer);
CREATE TABLE policy_rename_control (id integer);
CREATE POLICY rename_guard ON policy_rename_target USING (
  EXISTS (SELECT 1 FROM policy_rename_source WHERE id > 0)
);
CREATE POLICY independent_guard ON policy_rename_control USING (id > 0);
ALTER TABLE policy_rename_source RENAME TO policy_source_renamed;
