CREATE SCHEMA other;

CREATE TABLE lines (
  user_id uuid
);

CREATE TABLE other."Users" (
  id uuid
);

ALTER TABLE other."Users" ADD UNIQUE (id);
ALTER TABLE lines ADD CONSTRAINT fk FOREIGN KEY (user_id) REFERENCES other."Users" (id);
