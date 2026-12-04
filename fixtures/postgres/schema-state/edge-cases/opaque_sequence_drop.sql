DO $body$
BEGIN
  EXECUTE 'CREATE SEQUENCE ' || quote_ident('untracked_sequence');
END
$body$;

CREATE TABLE uses_untracked_sequence (
  id integer DEFAULT nextval('untracked_sequence'::regclass)
);
DROP SEQUENCE IF EXISTS untracked_sequence CASCADE;
