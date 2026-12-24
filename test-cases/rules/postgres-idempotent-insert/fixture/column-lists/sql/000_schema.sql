CREATE TABLE g (a int, b int, c int, k int GENERATED ALWAYS AS (b) STORED UNIQUE, arr int[]);
CREATE TABLE p (a int, b int, k int UNIQUE);
CREATE TABLE e (a int, b int, email text);
CREATE UNIQUE INDEX e_b_email ON e (b, lower(email));
CREATE TABLE r (id int PRIMARY KEY, a int, b int, c int);
CREATE FUNCTION audit() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RETURN NEW; END $$;
CREATE TRIGGER r_audit AFTER UPDATE OF b ON r FOR EACH ROW EXECUTE FUNCTION audit();
