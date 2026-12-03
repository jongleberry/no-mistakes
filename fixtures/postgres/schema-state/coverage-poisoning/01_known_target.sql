CREATE TABLE accounts (
  id bigint PRIMARY KEY,
  legacy text,
  email text NOT NULL
);

CREATE TABLE orders (
  id bigint PRIMARY KEY,
  account_id bigint NOT NULL REFERENCES accounts (id)
);

-- Known-target opaque ALTER: marks only accounts columns/constraints/indexes Unknown.
ALTER TABLE accounts DROP COLUMN legacy;

-- CREATE TABLE LIKE: marks only copied.columns Unknown.
CREATE TABLE copied (LIKE accounts);
