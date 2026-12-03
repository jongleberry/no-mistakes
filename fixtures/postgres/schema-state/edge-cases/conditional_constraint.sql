CREATE TABLE conditional_key (id integer PRIMARY KEY);
CREATE TABLE stable_key (id integer PRIMARY KEY);
DO $body$
BEGIN
  IF random() < 0.5 THEN
    EXECUTE 'ALTER TABLE conditional_key DROP CONSTRAINT conditional_key_pkey';
  END IF;
END
$body$;

CREATE TABLE referenced_key (id integer PRIMARY KEY);
CREATE TABLE referencing_key (id integer REFERENCES referenced_key (id));
ALTER TABLE referenced_key DROP CONSTRAINT referenced_key_pkey CASCADE;
