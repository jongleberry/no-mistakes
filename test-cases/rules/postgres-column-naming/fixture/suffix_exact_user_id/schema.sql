CREATE TABLE account_members (
  user_id uuid
);

CREATE TABLE users (
  id uuid
);

ALTER TABLE users ADD UNIQUE (id);
ALTER TABLE account_members ADD CONSTRAINT fk FOREIGN KEY (user_id) REFERENCES users (id);
