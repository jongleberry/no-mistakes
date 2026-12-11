CREATE TABLE orders (
  owner_id uuid
);

CREATE TABLE audits (
  xuser_id uuid
);

CREATE TABLE markers (
  "user" uuid
);

CREATE TABLE users (
  id uuid
);

ALTER TABLE users ADD UNIQUE (id);
ALTER TABLE orders ADD CONSTRAINT fk FOREIGN KEY (owner_id) REFERENCES users (id);
ALTER TABLE audits ADD CONSTRAINT fk FOREIGN KEY (xuser_id) REFERENCES users (id);
ALTER TABLE markers ADD CONSTRAINT fk FOREIGN KEY ("user") REFERENCES users (id);
