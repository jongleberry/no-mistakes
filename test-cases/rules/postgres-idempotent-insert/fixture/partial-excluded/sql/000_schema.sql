CREATE TABLE foo (id integer PRIMARY KEY, n integer, values integer[] UNIQUE, grid integer[]);
CREATE TABLE bar (id integer PRIMARY KEY, values integer[]);
CREATE FUNCTION touch() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RETURN NEW; END $$;
CREATE TRIGGER bar_touch AFTER UPDATE ON bar FOR EACH ROW EXECUTE FUNCTION touch();
