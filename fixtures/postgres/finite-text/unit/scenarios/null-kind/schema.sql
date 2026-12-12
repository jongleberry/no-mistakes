CREATE TABLE accounts (
  kind text
);

ALTER TABLE accounts ADD CONSTRAINT ck CHECK ((kind IS NULL));
