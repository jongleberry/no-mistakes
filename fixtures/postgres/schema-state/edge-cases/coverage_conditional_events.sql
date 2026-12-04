CREATE TABLE contingent (id bigint, value text);
ALTER TABLE contingent ADD CONSTRAINT positive CHECK (id > 0) NOT VALID;
CREATE TABLE retained (id bigint);
DO $body$
BEGIN
  IF current_user = 'migration_role' THEN
    EXECUTE 'ALTER TABLE contingent ALTER COLUMN id SET NOT NULL';
    EXECUTE 'ALTER TABLE contingent ALTER COLUMN id ADD GENERATED ALWAYS AS IDENTITY';
    EXECUTE 'ALTER TABLE contingent ADD CONSTRAINT by_id UNIQUE (id)';
    EXECUTE 'ALTER TABLE contingent VALIDATE CONSTRAINT positive';
    EXECUTE 'CREATE INDEX contingent_value_idx ON contingent (value)';
    EXECUTE 'COMMENT ON TABLE contingent IS ''conditional''';
    EXECUTE 'COMMENT ON COLUMN contingent.value IS ''conditional''';
  END IF;
END
$body$;
