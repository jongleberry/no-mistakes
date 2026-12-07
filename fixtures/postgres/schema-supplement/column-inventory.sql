CREATE TABLE entries (id bigint);
CREATE TABLE copied (id bigint);
DO $$ BEGIN IF true THEN ALTER TABLE copied ALTER COLUMN id SET DEFAULT 1; END IF; END $$;
