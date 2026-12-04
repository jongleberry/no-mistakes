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

CREATE TABLE may_disappear (id integer);
DO $body$
BEGIN
  IF random() < 0.5 THEN
    EXECUTE 'ALTER TABLE stable_key ALTER COLUMN id SET DEFAULT 0';
    EXECUTE 'DROP TABLE may_disappear';
  END IF;
END
$body$;

CREATE TABLE referenced_column (id integer PRIMARY KEY, other integer);
CREATE TABLE referencing_column (id integer REFERENCES referenced_column (id));
ALTER TABLE referenced_column DROP COLUMN id CASCADE;
