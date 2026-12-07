CREATE INDEX only_first_idx ON ONLY app_ddl.first_table (id);
CREATE INDEX ordinary_idx ON app_ddl.second_table (id);
CREATE INDEX only_third_idx ON ONLY app_ddl.third_table (id);
CREATE TABLE app_ddl.table_copy (LIKE app_ddl.first_table);
CREATE TRIGGER missing_list AFTER INSERT ON app_ddl.first_table FOR EACH ROW EXECUTE FUNCTION app_ddl.audit_row;
CREATE TRIGGER unclosed_arguments AFTER INSERT ON app_ddl.first_table FOR EACH ROW EXECUTE FUNCTION app_ddl.audit_row(
ALTER INDEX app_ddl.only_first_idx SEQUENCE NAME app_ddl.unrelated_seq RENAME TO renamed_idx;
