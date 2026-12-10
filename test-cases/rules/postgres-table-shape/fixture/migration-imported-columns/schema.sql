CREATE SCHEMA original;
CREATE TABLE original.t (id bigint);
CREATE TABLE original.tbl_entries (
    id text PRIMARY KEY,
    parent_id text REFERENCES original.tbl_entries (id)
);
CREATE FUNCTION original.track() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RETURN NEW; END $$;
CREATE TRIGGER audit BEFORE INSERT ON original.tbl_entries FOR EACH ROW EXECUTE FUNCTION original.track();
ALTER SCHEMA original RENAME TO app;
