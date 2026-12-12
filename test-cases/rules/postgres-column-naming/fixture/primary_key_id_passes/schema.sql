CREATE TABLE premium_accounts (
  id uuid
);

CREATE TABLE accounts (
  id uuid
);

ALTER TABLE accounts ADD UNIQUE (id);
ALTER TABLE premium_accounts ADD CONSTRAINT fk FOREIGN KEY (id) REFERENCES accounts (id);
