CREATE TABLE orders (
  user_id uuid
);

CREATE TABLE audits (
  owner_user_id uuid
);

CREATE TABLE users (
  id uuid
);

ALTER TABLE users ADD UNIQUE (id);
ALTER TABLE orders ADD CONSTRAINT fk FOREIGN KEY (user_id) REFERENCES users (id);
ALTER TABLE audits ADD CONSTRAINT fk FOREIGN KEY (owner_user_id) REFERENCES users (id);
