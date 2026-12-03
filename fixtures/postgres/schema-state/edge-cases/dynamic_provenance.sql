CREATE TABLE preceding (id integer);

DO $body$
BEGIN
  EXECUTE $sql$CREATE TABLE dynamic_provenance (
    id integer PRIMARY KEY
  )$sql$;
  EXECUTE $sql$ALTER TABLE dynamic_provenance ADD COLUMN code text UNIQUE$sql$;
  EXECUTE $sql$ALTER TABLE dynamic_provenance ADD CONSTRAINT nonempty_code CHECK (code <> '')$sql$;
END
$body$;
