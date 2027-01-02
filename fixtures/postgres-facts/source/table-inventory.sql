CREATE TABLE packages (weight int);
DROP TABLE packages;
CREATE TABLE packages (label text);
CREATE TABLE summary AS SELECT weight FROM packages;
DO $$ BEGIN EXECUTE 'CREATE TABLE indirect (payload text)'; END $$;
