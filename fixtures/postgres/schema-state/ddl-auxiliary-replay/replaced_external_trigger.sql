CREATE VIEW replaced_external_view AS SELECT 0 AS item;
CREATE TRIGGER external_insert INSTEAD OF INSERT ON replaced_external_view
  FOR EACH ROW EXECUTE FUNCTION auxiliary_external.derived_trigger();
CREATE OR REPLACE VIEW replaced_external_view AS SELECT 1 AS item;
