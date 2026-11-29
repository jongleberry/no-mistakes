CREATE TABLE accounts (
  id integer PRIMARY KEY,
  confirmed_id integer NOT NULL,
  legacy_id integer,
  optional_id integer
);
INSERT INTO accounts VALUES (1, 100, NULL, NULL);
ALTER TABLE accounts ADD CONSTRAINT accounts_legacy_id_not_null NOT NULL legacy_id NOT VALID;
