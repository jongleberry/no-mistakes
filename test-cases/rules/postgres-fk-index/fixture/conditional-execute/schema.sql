CREATE TABLE parents (id int PRIMARY KEY);
CREATE TABLE children (existing int);
DO $$
BEGIN
  EXECUTE 'ALTER TABLE children ADD COLUMN IF NOT EXISTS existing int REFERENCES parents(id)';
  EXECUTE 'ALTER TABLE children ADD COLUMN IF NOT EXISTS added int REFERENCES parents(id)';
END $$;
