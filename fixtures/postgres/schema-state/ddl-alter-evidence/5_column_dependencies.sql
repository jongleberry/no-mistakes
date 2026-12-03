CREATE TABLE unenumerated AS SELECT 42 AS hidden;
ALTER TABLE unenumerated ALTER COLUMN hidden SET NOT NULL;
ALTER TABLE unenumerated DROP COLUMN hidden;
ALTER TABLE IF EXISTS absent_table ALTER COLUMN absent_column SET NOT NULL;

CREATE TABLE dropping_only_parent (local_value integer);
CREATE TABLE dropping_only_child () INHERITS (dropping_only_parent);
CREATE TABLE dropping_only_grandchild () INHERITS (dropping_only_child);
ALTER TABLE ONLY dropping_only_parent DROP COLUMN local_value;

CREATE TABLE local_column_parent (local_value integer);
CREATE TABLE local_column_child (local_value integer) INHERITS (local_column_parent);
CREATE TABLE local_column_grandchild () INHERITS (local_column_child);
ALTER TABLE local_column_parent DROP COLUMN local_value;

CREATE TABLE nullable_parent (value integer NOT NULL);
CREATE TABLE unaffected_parent (value integer NOT NULL);
CREATE TABLE retained_nullability () INHERITS (nullable_parent, unaffected_parent);
CREATE TABLE changed_nullability () INHERITS (nullable_parent);
CREATE TABLE nullability_grandchild () INHERITS (changed_nullability);
ALTER TABLE nullable_parent ALTER COLUMN value DROP NOT NULL;
ALTER TABLE ONLY changed_nullability ALTER COLUMN value SET DEFAULT 1;
ALTER TABLE ONLY nullability_grandchild ALTER COLUMN value SET NOT NULL;

CREATE TABLE sequence_owner (id serial);
CREATE TABLE uses_sequence (id integer DEFAULT nextval('sequence_owner_id_seq'::regclass));
CREATE TABLE independent_columns (id integer);
ALTER TABLE sequence_owner DROP COLUMN id CASCADE;
